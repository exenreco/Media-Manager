# Media Manager 1.0.9

- Add a Microsoft Store MSIX packaging workflow using the reserved app identity.
- Let Microsoft Store manage updates for packaged Windows installations; standalone installations keep the GitHub updater.
- Document the Windows Store app and permanent Desktop Pro add-on, including publication and testing requirements.

The preceding 1.0.8 Store package passed workspace tests, Windows SDK packaging, and Partner Center package validation and is in certification. This GitHub release does not change that submitted package. Pro metadata is configured, but Windows purchase/restore testing and tax/payout setup remain outstanding.

Android version code: **1000018**. CI Android APK/AAB files require signing with the existing upload key before stable promotion. iOS downloads are Simulator-only, not device IPAs. macOS packages are ad-hoc signed without Developer ID notarization. Windows publisher signing depends on repository configuration. The unsigned Microsoft Store MSIX is for Partner Center upload, not direct installation.
