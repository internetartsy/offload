---
name: osmorelay-phone
description: Work on OsmoRelay V2 Phone, the phone-to-computer flow (iPhone app, Android app, the Python receiver they send to, and the shared upload protocol). Use when changing, running, testing, packaging or shipping anything under phone/, including TestFlight builds and protocol changes.
---

# OsmoRelay V2 Phone

Phone → receiver on the computer, same Wi-Fi. Everything lives in `phone/`;
never import from `desktop/`.

## 1. Before changing code

- Read `phone/CLAUDE.md` and the part you are changing.
- If the change touches a shared copy in `receiver/` (`desktop.py`,
  `places.py`, `limits.py`, `install.sh`, `install.bat`,
  `templates/locked.html`), make the identical edit in `desktop/` too.

## 2. Make the change

| Change | Where | Check against |
| --- | --- | --- |
| Upload protocol | `PROTOCOL.md` + `receiver/app.py` + `ios/OsmoRelayUploader/Sources/OsmoRelayUploader/Uploader.swift` + `android/.../Uploader.kt` | receiver tests, `swift test`, `gradle test`, then the iOS interop test |
| Receiver route or page | `receiver/app.py`, `receiver/templates/` | `receiver/tests/test_app.py`, `test_auth.py` route list, `test_browser.py` |
| Resume / chunk logic | `receiver/app.py` (`Partial`) | `receiver/tests/test_resumable.py` |
| TLS / pinning | `receiver/tls.py`, Swift `PinnedSession.swift`, Kotlin `TlsPinning.kt` | `test_tls.py`, `TlsPinningTest.kt` |
| iPhone screens | `ios/OsmoRelayApp/Sources/` | app tests (`xcodebuild … test`), then the simulator |
| QR / link parsing | `ios/OsmoRelayUploader/Sources/OsmoRelayUploader/ConnectionLink.swift` | `ConnectionLinkTests.swift` |

## 3. Test

```bash
cd phone/receiver && ./venv/bin/python -m pytest tests -q
cd phone/ios/OsmoRelayUploader && swift test
cd phone/ios/OsmoRelayApp && xcodegen && xcodebuild -project OsmoRelay.xcodeproj -scheme OsmoRelay -destination 'platform=iOS Simulator,name=iPhone 16e' test
cd phone/android && gradle test
sh tools/check-shared.sh        # from the repository root
```

Interop (proves the protocol doc is true): start the receiver, then
`OSMORELAY_TEST_URL=http://localhost:8787 OSMORELAY_TEST_TOKEN=<token> swift test --filter InteropTests`.

## 4. Package and ship

- Receiver: ask the person to quit it, then `receiver/packaging/build.sh` →
  `dist/OsmoRelay Receiver.app`.
- iPhone: `TEAM_ID=<their team> ios/OsmoRelayApp/testflight.sh`. Never invent a
  team ID or bundle ID; ask.

## Don't

- Don't log or display the token (show host:port only).
- Don't add camera or Bluetooth code here; that is V1.
- Don't run anything that opens a window during tests.
