# OsmoRelay for iPhone → TestFlight

An iPhone-only app (iOS 16+) that sends clips from Photos or Files to the
OsmoRelay receiver on a computer, using the resumable upload library in
`../OsmoRelayUploader`.

- **Connect:** scan the QR code from the receiver's *Phone upload* page, or paste
  its link. The token is stored in the Keychain; the address in UserDefaults.
- **Send:** pick from Photos (no photo-library permission needed) or Files.
  Original format and full quality; uploads resume after a dropped connection.
- **HTTPS:** a link with `&fp=<SHA-256>` pins the receiver's certificate.

## One-time setup

1. Apple Developer Program membership, signed in to Xcode (Settings → Accounts).
2. In [App Store Connect](https://appstoreconnect.apple.com) → Apps → **+**, create
   the app with bundle id `dev.osmorelay.uploader`. If that id is taken, change
   `PRODUCT_BUNDLE_IDENTIFIER` in `project.yml` (and `Keychain.service` in
   `Sources/ConnectionStore.swift`).
3. `brew install xcodegen`

## Upload a build

```bash
TEAM_ID=YOURTEAMID ./testflight.sh
```

It regenerates the Xcode project, runs the tests, archives a signed Release
build and uploads it. Then, in App Store Connect → TestFlight: add the build to
an internal group (instant) or an external group (Apple reviews the first one).

Prefer Xcode? `xcodegen && open OsmoRelay.xcodeproj`, set your team on the
OsmoRelay target, then Product → Archive → Distribute App → TestFlight.

## Already handled for review

| Item | Where |
| --- | --- |
| iPhone only, portrait | `TARGETED_DEVICE_FAMILY = 1`, Info.plist |
| Camera, local-network prompts | `NSCameraUsageDescription`, `NSLocalNetworkUsageDescription` |
| Plain HTTP on the LAN only | ATS `NSAllowsLocalNetworking` (no global exemption) |
| Export compliance | `ITSAppUsesNonExemptEncryption = NO` (standard HTTPS only) |
| Privacy manifest | `Resources/PrivacyInfo.xcprivacy`: no tracking, no data collected |
| App icon | `Resources/Assets.xcassets/AppIcon.appiconset` (placeholder: replace before App Store) |

## Develop

```bash
xcodegen && open OsmoRelay.xcodeproj      # app
cd ../OsmoRelayUploader && swift test     # upload library
```
