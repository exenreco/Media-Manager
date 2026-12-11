# Microsoft Store

## Reserved products

| Field | Value |
| --- | --- |
| App | Media Manager: TV & Movies |
| Store ID | `9NJNC896L3G2` |
| Package identity | `Telephonics.MediaManagerTVMovies` |
| Publisher | `CN=68AC1ED0-3A20-4DE9-BE4E-A9C4D1EC6A4A` |
| Publisher display name | Telephonics |
| Package family | `Telephonics.MediaManagerTVMovies_raxwrhkdhhkn8` |
| Pro add-on | `9PJTL5F6ND3K` |
| Pro offer token | `desktop_pro` |

The app is free. Pro is a permanent Durable purchase with a USD 10.99 base
price, removing the desktop free-tier rename cooldown. It is separate from
mobile ad removal. The Store supplies localized prices and verified licenses.

## Package build

Run `.github/workflows/windows-store.yml` with workflow_dispatch, or push a
`codex/windows-store-*` build branch. It runs workspace tests and builds the
Windows MSVC app and server, then invokes `scripts/package_msix.py` with the
Windows SDK MakePri and MakeAppx tools. The `microsoft-store-package` artifact
contains an unsigned x64 MSIX, SHA-256 checksum and listing logos. Microsoft
Store signs the distributed package; this unsigned file is intended for upload,
not direct installation.

The manifest targets Windows Desktop 10.0.19041.0 and later. The app requires
Microsoft Edge WebView2 Runtime. `runFullTrust` is requested for the existing
desktop process and user-directed library filesystem operations; Microsoft
reviews its justification during certification. Packaged installations defer
updates to Microsoft Store instead of running the standalone GitHub updater.

## Submission status — December 10, 2026

Version 1.0.8.0 passed the CI build and Partner Center package validation.
Pricing, properties, English listing, a real desktop screenshot, and age ratings
are saved. The IARC preview reports Everyone / 3+ with in-app purchases.
The desktop capability justification and reviewer instructions are saved.
Submission 1 was submitted successfully and shows **In certification**, at the
pre-processing stage. Publishing is set to begin after certification passes.

Pro metadata is complete but cannot be submitted until the parent app is
published and the owner completes tax and payout setup. Actual Windows Store
purchase, restore, and packaged-runtime acceptance testing remain outstanding.
Do not treat metadata creation or package validation as purchase verification
or certification approval.

[App submission](https://partner.microsoft.com/en-us/dashboard/products/9NJNC896L3G2/overview)
 · [Pro submission](https://partner.microsoft.com/en-us/dashboard/products/9PJTL5F6ND3K/overview)
