# Media Manager 1.0.7

- Expanded mobile Get Started screens show welcome information on the left and library connection settings on the right.
- Supported foldables progressively blur the right half of the interface as the hinge closes, clearing it as the device opens.
- Native banners hide while hinge blur is active. Devices without hinge data retain a clear interface.
- Android observes the API 30+ hinge sensor. iOS hinge animation requires iOS 27.1+ and a compatible build SDK; older SDK builds retain the responsive layout without hinge animation.

Android version code: **1000016**. Android packages use the existing upload key. iOS packages are Simulator-only; device signing is not configured. macOS packages are ad-hoc signed without Developer ID notarization. Windows publisher signing depends on repository configuration.

The preceding source build launched successfully in Android foldable and Android Desktop emulators. Android Desktop is not full ChromeOS. Physical hinge behavior remains unverified. Platform packaging and compilation are checked by the release workflows.
