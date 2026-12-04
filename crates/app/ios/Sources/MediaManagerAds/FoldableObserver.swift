import UIKit
import WebKit

/// Hinge input is independent of advertising and never used to guess layout size.
@MainActor
final class FoldableObserver {
    private weak var browser: WKWebView?
    private var interaction: UIInteraction?
    private var boundsObservation: NSKeyValueObservation?
    private var viewportSize: CGSize?
    private var lastAngle: CGFloat?
    private var lastPartial: Bool?
    private var available = false
    private var angle: CGFloat = 180
    private var partial = false

    func start(_ browser: WKWebView) {
        stop()
        self.browser = browser
        // The document is a fixed app shell with independently scrolling pages.
        // WebKit can retain a fractional zoom/content offset when Duo switches
        // displays. Fit the new viewport without disabling deliberate pinch zoom.
        browser.scrollView.bounces = false
        browser.scrollView.alwaysBounceHorizontal = false
        browser.scrollView.alwaysBounceVertical = false
        browser.scrollView.showsVerticalScrollIndicator = false
        browser.scrollView.showsHorizontalScrollIndicator = false
        boundsObservation = browser.observe(\.bounds, options: [.new]) { [weak self] _, _ in
            Task { @MainActor in self?.fitViewport() }
        }
        fitViewport()
        publish(available: false, angle: 180)
        #if MEDIA_MANAGER_HINGE_API
        if #available(iOS 27.1, *) {
            let observer = UIHingeInteraction { [weak self] _, update in
                guard let self else { return }
                guard let hinge = update.hinge, hinge.status != .unknown, hinge.angle.isFinite else {
                    self.lastAngle = nil
                    self.lastPartial = nil
                    self.publish(available: false, angle: 180)
                    return
                }
                let degrees = min(180, max(0, hinge.angle * 180 / .pi))
                let partial = hinge.status == .partiallyOpen
                if let previous = self.lastAngle, abs(previous - degrees) < 0.5,
                   self.lastPartial == partial { return }
                let postureChanged = self.lastPartial != partial
                self.lastAngle = degrees
                self.lastPartial = partial
                if postureChanged { self.fitViewport(force: true) }
                self.publish(available: true, angle: degrees, partial: partial)
            }
            interaction = observer
            browser.addInteraction(observer)
            return
        }
        #endif
        publish(available: false, angle: 180)
    }

    func stop() {
        boundsObservation?.invalidate(); boundsObservation = nil; viewportSize = nil
        if let interaction { browser?.removeInteraction(interaction) }
        interaction = nil; browser = nil; lastAngle = nil; lastPartial = nil
    }

    func refresh() { publish(available: available, angle: angle, partial: partial) }

    private func fitViewport(force: Bool = false) {
        guard let browser, browser.bounds.width > 0, browser.bounds.height > 0 else { return }
        let size = browser.bounds.size
        guard force || size != viewportSize else { return }
        viewportSize = size
        browser.scrollView.setZoomScale(1, animated: false)
        browser.scrollView.setContentOffset(.zero, animated: false)
    }

    private func publish(available: Bool, angle: CGFloat, partial: Bool = false) {
        self.available = available; self.angle = angle; self.partial = partial
        guard let bytes = try? JSONSerialization.data(withJSONObject: ["available": available, "angle": Double(angle), "partial": partial]),
              let json = String(data: bytes, encoding: .utf8) else { return }
        browser?.evaluateJavaScript("window.mediaManagerFoldState=\(json);window.dispatchEvent(new CustomEvent('media-manager-fold',{detail:window.mediaManagerFoldState}));")
    }
}
