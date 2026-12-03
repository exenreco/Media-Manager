import UIKit
import WebKit
import GoogleMobileAds
import UserMessagingPlatform

/// Only trusted layout, privacy and fullscreen commands cross WebKit. The SDK owns ad clicks.
@MainActor
@objc(MediaManagerAds)
public final class MediaManagerAds: NSObject, WKScriptMessageHandler, BannerViewDelegate {
    private weak var controller: UIViewController?
    private weak var browser: WKWebView?
    private var adView: BannerView?
    private var bannerWidth: CGFloat = 0
    private var adClip: UIView?
    private var displayLink: CADisplayLink?
    private var expiry: Timer?
    private var geometry: [String: Any]?
    private var started = false
    private var disposed = false
    private var loading = false
    private var consentInFlight = false
    private var initializing = false
    private static var sdkReady = false
    private lazy var billing = AdRemovalBilling(
        publish: { [weak self] value in
            guard let bytes = try? JSONSerialization.data(withJSONObject: value),
                  let json = String(data: bytes, encoding: .utf8) else { return }
            self?.browser?.evaluateJavaScript("window.mediaManagerBillingState?.(\(json))")
        }, changed: { [weak self] in self?.billingChanged() })
    private lazy var fullscreen: FullscreenAds = FullscreenAds(controller: controller,
        allowed: { [weak self] in self?.disposed == false && self?.billing.suppressesAds == false && Self.sdkReady && ConsentInformation.shared.canRequestAds && UIApplication.shared.applicationState == .active },
        permanentAdFree: { [weak self] in self?.billing.owned == true },
        publish: { [weak self] value in
            var payload = value
            payload["privacyRequired"] = ConsentInformation.shared.privacyOptionsRequirementStatus == .required
            guard let bytes = try? JSONSerialization.data(withJSONObject: payload), let json = String(data: bytes, encoding: .utf8) else { return }
            self?.browser?.evaluateJavaScript("window.mediaManagerFullscreenState?.(\(json))")
        }, changed: { [weak self] in self?.positionAd(); if self?.fullscreen.suppressed == false { self?.loadAd() } })

    public override init() { super.init() }

    @objc public func attach(_ address: UInt64) {
        guard let pointer = UnsafeRawPointer(bitPattern: UInt(address)) else { return }
        let host = Unmanaged<UIViewController>.fromOpaque(pointer).takeUnretainedValue()
        controller = host
        MediaManagerSceneDelegate.adopt(host.view.window)
        disposed = false
        attachBrowser(remaining: 60)
    }

    private func attachBrowser(remaining: Int) {
        guard !disposed, browser == nil, let controller else { return }
        guard let web = findWebView(controller.view) else {
            if remaining > 0 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in self?.attachBrowser(remaining: remaining - 1) }
            }
            return
        }
        // Wry's legacy autoresizing mask includes flexible margins, which can
        // shrink and offset its WebView when moving the window into a scene.
        web.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        if let parent = web.superview { web.frame = parent.bounds }
        browser = web
        web.configuration.userContentController.add(self, name: "MediaManagerAds")
        billing.start()
        displayLink = CADisplayLink(target: self, selector: #selector(positionAd))
        displayLink?.add(to: .main, forMode: .common)
        NotificationCenter.default.addObserver(self, selector: #selector(hide),
            name: UIApplication.willResignActiveNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(resumeBilling),
            name: UIApplication.didBecomeActiveNotification, object: nil)
    }

    @objc public func detach() {
        disposed = true
        billing.close()
        fullscreen.close()
        browser?.configuration.userContentController.removeScriptMessageHandler(forName: "MediaManagerAds")
        displayLink?.invalidate(); displayLink = nil
        NotificationCenter.default.removeObserver(self)
        discardAd()
        browser = nil; controller = nil; geometry = nil
    }

    private func findWebView(_ view: UIView) -> WKWebView? {
        if let web = view as? WKWebView { return web }
        for child in view.subviews { if let web = findWebView(child) { return web } }
        return nil
    }

    public func userContentController(_ userContentController: WKUserContentController,
                                     didReceive message: WKScriptMessage) {
        guard !disposed, message.frameInfo.isMainFrame,
              let url = message.frameInfo.request.url,
              url.scheme == "dioxus", url.host == "index.html",
              let text = message.body as? String, let data = text.data(using: .utf8),
              let command = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
        else { return }
        switch command["type"] as? String {
        case "billing-state": billing.start(); billing.state()
        case "billing-buy":
            if UIApplication.shared.applicationState == .active &&
                !fullscreen.presenting && controller?.presentedViewController == nil {
                billing.buy()
            }
        case "billing-restore":
            if UIApplication.shared.applicationState == .active &&
                !fullscreen.presenting && controller?.presentedViewController == nil {
                billing.refresh(restore: true)
            }
        case "fullscreen-state":
            fullscreen.state(); fullscreen.load()
            if !started || !Self.sdkReady { started = true; requestConsent() }
        case "interstitial": fullscreen.show(reward: false)
        case "rewarded":
            if billing.suppressesAds {
                fullscreen.state(billing.owned ? "All ads removed." : "Checking purchase status. Please try again shortly.")
            } else if !ConsentInformation.shared.canRequestAds {
                requestConsent()
            } else if !Self.sdkReady {
                fullscreen.state("Starting advertising… Please try again shortly.")
                initializeAds()
            } else {
                fullscreen.show(reward: true)
            }
        case "bounds":
            geometry = command
            positionAd()
            if Self.sdkReady { loadAd() }
            if !started && command["eligible"] as? Bool == true {
                started = true; requestConsent()
            }
        case "retry":
            if !loading && !consentInFlight && geometry?["eligible"] as? Bool == true {
                started = true; requestConsent()
            }
        case "hide": geometry = nil; hide()
        case "privacy": presentPrivacyOptions()
        default: break
        }
    }

    @objc private func resumeBilling() { billing.refresh() }

    private func billingChanged() {
        guard !disposed else { return }
        if billing.suppressesAds {
            loading = false
            discardAd(); fullscreen.reset()
            browser?.evaluateJavaScript("window.mediaManagerAdSetHidden?.(true)")
            report(billing.owned ? "All ads removed." : "Checking purchase status…")
        } else {
            fullscreen.state()
            if !started || !Self.sdkReady { started = true; requestConsent() }
            else { loadAd(); fullscreen.load() }
        }
    }

    private func requestConsent() {
        guard !disposed, !billing.suppressesAds, !consentInFlight else { return }
        consentInFlight = true
        report("Checking advertising privacy choices…")
        fullscreen.state("Checking advertising privacy choices…")
        ConsentInformation.shared.requestConsentInfoUpdate(with: RequestParameters()) { [weak self] error in
            guard let self, !self.disposed, let controller = self.controller else { return }
            guard !self.billing.suppressesAds else { self.consentInFlight = false; return }
            self.updatePrivacyButton()
            guard error == nil else {
                self.consentInFlight = false
                if ConsentInformation.shared.canRequestAds { self.initializeAds() }
                else { self.consentUnavailable(error) }
                return
            }
            ConsentForm.loadAndPresentIfRequired(from: controller) { [weak self] error in
                guard let self, !self.disposed else { return }
                self.consentInFlight = false
                self.updatePrivacyButton()
                if ConsentInformation.shared.canRequestAds { self.initializeAds() }
                else { self.consentUnavailable(error) }
            }
        }
    }

    private func consentUnavailable(_ error: Error?) {
        let message: String
        if let error {
            let detail = error as NSError
            NSLog("MediaManagerAds consent failed: %@", detail.description)
            message = "Advertising privacy check failed (code \(detail.code)). Check your connection or DNS/content blocker, then try again."
        } else {
            message = "Advertising privacy choices do not currently allow ads. Please check your privacy options and try again."
        }
        collapse(message)
        fullscreen.state(message)
    }

    private func presentPrivacyOptions() {
        guard ConsentInformation.shared.privacyOptionsRequirementStatus == .required,
              let controller, !disposed else { return }
        loading = false
        discardAd(); fullscreen.reset()
        ConsentForm.presentPrivacyOptionsForm(from: controller) { [weak self] error in
            guard let self, !self.disposed else { return }
            self.updatePrivacyButton()
            if error == nil && ConsentInformation.shared.canRequestAds { self.initializeAds() }
            else { self.collapse() }
        }
    }

    private func updatePrivacyButton() {
        fullscreen.state()
        let required = ConsentInformation.shared.privacyOptionsRequirementStatus == .required
        browser?.evaluateJavaScript("document.querySelectorAll('.ad-privacy').forEach(button => button.toggleAttribute('hidden', \(!required)))")
    }

    private func initializeAds() {
        guard !disposed, !billing.suppressesAds, ConsentInformation.shared.canRequestAds else { return }
        if Self.sdkReady { loadAd(); fullscreen.load(); return }
        guard !initializing else { return }; initializing = true
        report("Starting advertising…")
        MobileAds.shared.start { [weak self] _ in
            Self.sdkReady = true
            self?.initializing = false
            self?.loadAd(); self?.fullscreen.load()
        }
    }

    private func loadAd() {
        guard !disposed, !billing.suppressesAds, !fullscreen.suppressed, !loading, adView == nil,
              Self.sdkReady, let controller, let browser, let geometry,
              geometry["eligible"] as? Bool == true, ConsentInformation.shared.canRequestAds,
              let viewport = geometry["viewportWidth"] as? Double, viewport.isFinite, viewport > 0,
              let slotWidth = geometry["width"] as? Double, slotWidth.isFinite else { return }
        let width = floor(CGFloat(slotWidth / viewport) * browser.bounds.width)
        guard width >= 240, width <= 2000 else { return }
        loading = true; bannerWidth = width
        report("Loading banner…")
        let view = BannerView(adSize: inlineAdaptiveBanner(width: width, maxHeight: 60))
        #if DEBUG
        view.adUnitID = "ca-app-pub-3940256099942544/2435281174"
        #else
        view.adUnitID = "ca-app-pub-9696662815161119/5572970736"
        #endif
        view.rootViewController = controller
        view.delegate = self
        view.isHidden = true
        adView = view
        let clip = UIView(); clip.clipsToBounds = true; clip.addSubview(view)
        adClip = clip; browser.window?.addSubview(clip)
        view.load(Request())
    }

    public func bannerViewDidReceiveAd(_ bannerView: BannerView) {
        guard bannerView === adView, !disposed else { return }
        loading = false
        browser?.evaluateJavaScript("window.mediaManagerAdSetHidden?.(false)")
        report(""); positionAd()
    }

    public func bannerView(_ bannerView: BannerView, didFailToReceiveAdWithError error: Error) {
        guard bannerView === adView else { return }
        discardAd()
        NSLog("MediaManagerAds banner: %@", (error as NSError).description)
        collapse("Banner unavailable (code \((error as NSError).code)). You can retry.")
    }

    @objc private func positionAd() {
        guard let view = adView else { return }
        guard !loading else { hide(); return }
        guard !disposed, !billing.suppressesAds, !fullscreen.suppressed, UIApplication.shared.applicationState == .active,
              controller?.presentedViewController == nil,
              let browser, let window = browser.window, let geometry,
              geometry["visible"] as? Bool == true,
              let viewport = geometry["viewportWidth"] as? Double,
              viewport.isFinite && viewport > 0 else { hide(); return }
        let names = ["x", "y", "width", "height"]
        let values = names.compactMap { geometry[$0] as? Double }
        guard values.count == 4, values.allSatisfy({ $0.isFinite && abs($0) < 100_000 })
        else { hide(); return }
        let scale = browser.bounds.width / CGFloat(viewport)
        let rect = CGRect(x: CGFloat(values[0]) * scale, y: CGFloat(values[1]) * scale,
                          width: CGFloat(values[2]) * scale, height: CGFloat(values[3]) * scale)
        let clipValues = ["clipX", "clipY", "clipWidth", "clipHeight"].compactMap { geometry[$0] as? Double }
        guard clipValues.count == 4, clipValues.allSatisfy({ $0.isFinite && $0 >= 0 && $0 < 100_000 }) else { hide(); return }
        let clipRect = CGRect(x: CGFloat(clipValues[0]) * scale, y: CGFloat(clipValues[1]) * scale,
                              width: CGFloat(clipValues[2]) * scale, height: CGFloat(clipValues[3]) * scale)
        guard rect.width >= 239, rect.height >= 49, clipRect.width > 0, clipRect.height > 0,
              browser.bounds.insetBy(dx: -1, dy: -1).contains(clipRect), rect.insetBy(dx: -1, dy: -1).contains(clipRect)
        else { hide(); return }
        if abs(floor(rect.width) - bannerWidth) > 1 { discardAd(); loadAd(); return }
        adClip?.frame = browser.convert(clipRect, to: window)
        view.frame = CGRect(x: rect.minX - clipRect.minX, y: rect.minY - clipRect.minY, width: bannerWidth, height: min(60, rect.height))
        adClip?.isHidden = loading
        view.isHidden = loading
    }

    @objc private func hide() { adView?.isHidden = true; adClip?.isHidden = true }
    private func report(_ message: String, retry: Bool = false) {
        guard let bytes = try? JSONSerialization.data(withJSONObject: [message]),
              let array = String(data: bytes, encoding: .utf8) else { return }
        browser?.evaluateJavaScript("window.mediaManagerAdStatus?.(\(array)[0], \(retry))")
    }
    private func collapse(_ message: String = "No advertisement is available. You can retry.") {
        report(message, retry: true)
        hide()
        browser?.evaluateJavaScript("window.mediaManagerAdSetHidden?.(true)")
    }
    private func discardAd() {
        expiry?.invalidate(); expiry = nil
        adView?.delegate = nil; adView?.removeFromSuperview(); adClip?.removeFromSuperview(); adClip = nil; adView = nil; loading = false; bannerWidth = 0
    }
}
