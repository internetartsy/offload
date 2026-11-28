---
name: offload-phone
description: Work on Offload V2 Phone, the phone-to-computer flow (iPhone app, Android app and the shared upload protocol; the Python receiver was removed). Use when changing, running, testing or shipping anything under phone/, including TestFlight builds and protocol changes.
---

# Offload V2 Phone

Phone → a receiver on the computer, same Wi-Fi. Everything lives in `phone/`;
never import from `desktop/`. There is no receiver in the repo now (the Python
one was removed; see `phone/CLAUDE.md`), so changes here can't be tried end
to end until one exists.

## 1. Before changing code

- Read `phone/CLAUDE.md` and the part you are changing.

## 2. Make the change

| Change | Where | Check against |
| --- | --- | --- |
| Upload protocol | `PROTOCOL.md` + `ios/OsmoRelayUploader/Sources/OsmoRelayUploader/Uploader.swift` + `android/.../Uploader.kt` | `swift test`, `gradle test` |
| TLS / pinning | Swift `PinnedSession.swift`, Kotlin `TlsPinning.kt` | `TlsPinningTest.kt` |
| iPhone screens | `ios/OsmoRelayApp/Sources/` | app tests (`xcodebuild … test`), then the simulator |
| QR / link parsing | `ios/OsmoRelayUploader/Sources/OsmoRelayUploader/ConnectionLink.swift` | `ConnectionLinkTests.swift` |

## 3. Test

```bash
cd phone/ios/OsmoRelayUploader && swift test
cd phone/ios/OsmoRelayApp && xcodegen && xcodebuild -project OsmoRelay.xcodeproj -scheme OsmoRelay -destination 'platform=iOS Simulator,name=iPhone 16e' test
cd phone/android && gradle test
```

## 4. Ship

- iPhone: `TEAM_ID=<their team> ios/OsmoRelayApp/testflight.sh`. Never invent a
  team ID or bundle ID; ask.

## Don't

- Don't log or display the token (show host:port only).
- Don't add camera or Bluetooth code here; that is V1.
- Don't run anything that opens a window during tests.
