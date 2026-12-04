import UIKit
import WebKit

/// Hinge input is independent of advertising and never used to guess layout size.
@MainActor
final class FoldableObserver {
    private weak var browser: WKWebView?
    private var interaction: UIInteraction?
    private var lastAngle: CGFloat?
    private var available = false
    private var angle: CGFloat = 180

    func start(_ browser: WKWebView) {
        stop()
        self.browser = browser
        publish(available: false, angle: 180)
        #if MEDIA_MANAGER_HINGE_API
        if #available(iOS 27.1, *) {
            let observer = UIHingeInteraction { [weak self] _, update in
                guard let self else { return }
                guard let hinge = update.hinge, hinge.status != .unknown, hinge.angle.isFinite else {
                    self.lastAngle = nil
                    self.publish(available: false, angle: 180)
                    return
                }
                let degrees = min(180, max(0, hinge.angle * 180 / .pi))
                if let previous = self.lastAngle, abs(previous - degrees) < 0.5 { return }
                self.lastAngle = degrees
                self.publish(available: true, angle: degrees)
            }
            interaction = observer
            browser.addInteraction(observer)
            return
        }
        #endif
        publish(available: false, angle: 180)
    }

    func stop() {
        if let interaction { browser?.removeInteraction(interaction) }
        interaction = nil; browser = nil; lastAngle = nil
    }

    func refresh() { publish(available: available, angle: angle) }

    private func publish(available: Bool, angle: CGFloat) {
        self.available = available; self.angle = angle
        guard let bytes = try? JSONSerialization.data(withJSONObject: ["available": available, "angle": Double(angle)]),
              let json = String(data: bytes, encoding: .utf8) else { return }
        browser?.evaluateJavaScript("window.mediaManagerFoldState=\(json);window.dispatchEvent(new CustomEvent('media-manager-fold',{detail:window.mediaManagerFoldState}));")
    }
}
