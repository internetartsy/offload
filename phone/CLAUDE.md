# V2 Phone — guide for Claude

Phone → computer: iPhone and Android apps (and any phone browser) send clips
to the receiver on the computer over the same Wi-Fi, using the resumable
protocol in `PROTOCOL.md`. Skill: `offload-phone`
(`.claude/skills/offload-phone/SKILL.md`).

## Commands

| Part | Task | Command |
| --- | --- | --- |
| Receiver (`receiver/`) | Set up | `sh install.sh` |
| | Run | `./venv/bin/python desktop.py` (QR window) or `./venv/bin/python app.py` |
| | Test | `./venv/bin/python -m pytest tests -q` |
| | Package | `./packaging/build.sh` (macOS / Ubuntu) or `packaging\build.bat` (Windows); archive next to the app |
| iPhone library (`ios/OsmoRelayUploader/`) | Test | `swift test` |
| iPhone app (`ios/OsmoRelayApp/`) | Project | `xcodegen` (generated `OsmoRelay.xcodeproj` is not committed) |
| | Test | `xcodebuild -project OsmoRelay.xcodeproj -scheme OsmoRelay -destination 'platform=iOS Simulator,name=iPhone 16e' test` |
| | TestFlight | `TEAM_ID=… ./testflight.sh` (see `TESTFLIGHT.md`) |
| Android (`android/`) | Test | `gradle test` |

## Where things are

- `receiver/app.py` — pairing page (`/`), browser send page (`/send`),
  upload API (`/api/upload*`), files, QR, optional TLS (`tls.py`).
- `ios/OsmoRelayUploader/Sources/` — `Uploader`, `ConnectionLink` (QR/link
  parsing), `RangeMath`, models. `ios/OsmoRelayApp/Sources/` — SwiftUI screens,
  Keychain token store, upload queue, certificate pinning.
- `android/app/src/main/kotlin/dev/osmorelay/app/` — `MainActivity`,
  `Uploader`, `TlsPinning`, `RangeMath`.
- `receiver/desktop.py`, `places.py`, `limits.py`, `install.*` and
  `templates/locked.html` used to be shared with the Python desktop app; that
  app is now on the `python` branch, so these are the receiver's own files.

## Facts that are easy to get wrong

- `PROTOCOL.md`, `receiver/app.py`, the Swift `Uploader` and the Kotlin
  `Uploader` change together; prove it with the iOS interop test against a
  running receiver.
- The token is the whole access control: Keychain on iPhone, never logged,
  never shown on screen (only host:port is).
- Android disallows cleartext: the receiver must run with `OSMORELAY_TLS=1`.
- The iPhone app is iPhone-only (`TARGETED_DEVICE_FAMILY = 1`). Signing needs
  the person's Apple team; never invent one.
- No camera or Bluetooth code belongs here; that is V1.
