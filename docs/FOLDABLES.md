# Foldable mobile screens

Get Started uses two columns at widths of 780 CSS pixels and above: welcome
information on the left and connection settings on the right. Smaller windows
retain the single-column connection view and welcome modal. Resizing does not
remount the connection form or discard its values.

In portrait on iOS, page content spans the available screen width. Horizontal
camera safe-area insets apply to the titlebar rather than narrowing every page;
normal page padding and the top/bottom safe areas remain in place.

Native hinge data drives a separate visual effect: the right half of the web
interface blurs progressively while partially folded. Fully closed cover screens
and fully open screens remain clear. iOS hinge status takes precedence over angle
so a stale intermediate angle cannot blur the cover display after a handoff.
The overlay never intercepts input. Hinge events are coalesced per frame;
no angle is inferred from an accelerometer or window size. Native banner ads hide
while this effect is active so they cannot appear above the blur overlay.

- Android: API 30+ devices exposing `Sensor.TYPE_HINGE_ANGLE`. Observation stops
  when the activity pauses. Missing sensors leave the interface clear.
- iOS: iOS 27.1+ and an SDK exposing the public `UIHingeInteraction` header.
  The Swift package enables that code only when the selected Xcode SDK has the
  header. Older SDKs and devices still get responsive layout, with no simulated
  hinge blur. The observer belongs to the storage bridge, independently of ads.

The effect covers the app's web interface, not OS dialogs or native fullscreen
players. Physical hinge behavior requires validation on supported hardware.

References: [Android hinge sensor](https://developer.android.com/reference/android/hardware/Sensor#TYPE_HINGE_ANGLE),
[Apple UIHingeInteraction](https://developer.apple.com/documentation/uikit/uihingeinteraction).
