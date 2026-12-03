# Media Manager 1.0.5

- Shared sidebar for API settings, notifications, artwork downloads and media previews, with clearer toolbar icons.
- Notification history includes status labels, colors, local timestamps, dividers and a clear action.
- Improved connection form with inline media-root browsing, optional subfolders, contextual help, collapsible mobile pairing and an Or divider for desktop QR scanning.
- Improved scrolling around connection tabs and native advertisements; mobile navigation floats over page content.
- Walkthrough follows Notifications, API, Help and each navigation page with its content. Mobile welcome content appears in a reusable modal after startup.
- Android and iOS use a black branded splash with the app name, version and working progress bar. Desktop retains transparent artwork and stays visible longer after startup.
- Compact inline adaptive banners replace native ad cards above Get Started connections and the Details, Library, Artwork and Health headings. Consent, verified ad-free purchases and rewarded ad-free periods remain supported.

Android version code: **1000014**. Debug mobile builds use Google's test ad units. Android release packages require the existing private upload key. iOS remains Simulator-only because device signing is not configured. macOS packages are ad-hoc signed without Developer ID notarization. Windows publisher signing depends on repository configuration.

Validation includes Rust workspace checks, mobile SDK compilation, bridge tests and initial Android/iOS Simulator launch checks. A prior Android 16 tablet validation attempt was interrupted by an offline CI emulator; physical-device acceptance remains outstanding.
