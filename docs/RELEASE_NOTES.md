# Media Manager 1.0.8

- Fix an iOS startup crash caused by registering the native storage bridge again when leaving the splash screen.
- Clear hinge blur on fully closed cover screens and fully open screens; use iOS hinge status to reject stale angle readings.
- Let portrait iOS page content fill the cover screen while keeping camera-safe spacing around titlebar controls.
- Reset retained WebView zoom and offsets when the viewport or fold posture changes. Keep Get Started's settings grid within the available width.
- Hide mobile overlay scrollbars on pages, tables, and sheets while retaining scrolling. Desktop scrollbars are unchanged.
- Extend iOS launch validation through the splash transition and support explicit screenshot display selection on foldable simulators.

Local validation included a native iOS 27.2 simulator build, Duo open/partial/closed cycles, page-layout measurements, and Get Started/Settings checks. Physical-device fold behavior remains unverified. Platform compilation and packaging are checked by the release workflows.

Android version code: **1000017**. CI Android APK/AAB files are unsigned and require the existing private upload key before store distribution or stable-release promotion. iOS downloads are Simulator-only; App Store/TestFlight device builds are separate. macOS packages are ad-hoc signed without Developer ID notarization. Windows publisher signing depends on repository configuration.
