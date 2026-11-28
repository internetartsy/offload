# V2 Phone — guide for Claude

Phone → computer: iPhone and Android apps send clips to a receiver on the
computer over the same Wi-Fi, using the resumable protocol in `PROTOCOL.md`.
Skill: `offload-phone` (`.claude/skills/offload-phone/SKILL.md`).

**There is no receiver in this repo now.** The Python receiver
(`phone/receiver/`) was removed on 2026-11-29; to see or restore it:
`git show 4356712:phone/receiver/app.py`, or check out `4356712 -- phone/receiver`. Until a receiver exists again (most likely inside
the Tauri desktop app), the phone apps have nothing to send to. `PROTOCOL.md`
stays the contract any new receiver must implement.

## Commands

| Part | Task | Command |
| --- | --- | --- |
| iPhone library (`ios/OsmoRelayUploader/`) | Test | `swift test` |
| iPhone app (`ios/OsmoRelayApp/`) | Project | `xcodegen` (generated `OsmoRelay.xcodeproj` is not committed) |
| | Test | `xcodebuild -project OsmoRelay.xcodeproj -scheme OsmoRelay -destination 'platform=iOS Simulator,name=iPhone 16e' test` |
| | TestFlight | `TEAM_ID=… ./testflight.sh` (see `TESTFLIGHT.md`) |
| Android (`android/`) | Test | `gradle test` |

## Where things are

- `ios/OsmoRelayUploader/Sources/` — `Uploader`, `ConnectionLink` (QR/link
  parsing), `RangeMath`, models. `ios/OsmoRelayApp/Sources/` — SwiftUI screens,
  Keychain token store, upload queue, certificate pinning.
- `android/app/src/main/kotlin/dev/osmorelay/app/` — `MainActivity`,
  `Uploader`, `TlsPinning`, `RangeMath`.

## Facts that are easy to get wrong

- `PROTOCOL.md`, the Swift `Uploader` and the Kotlin `Uploader` change
  together. The iOS interop test (`InteropTests`) needs a running receiver,
  so it can't run until one exists again.
- The token is the whole access control: Keychain on iPhone, never logged,
  never shown on screen (only host:port is).
- Android disallows cleartext: a receiver must serve HTTPS.
- The iPhone app is iPhone-only (`TARGETED_DEVICE_FAMILY = 1`). Signing needs
  the person's Apple team; never invent one.
- No camera or Bluetooth code belongs here; that is V1.
