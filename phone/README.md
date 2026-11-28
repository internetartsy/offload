# Offload Phone (V2)

Sends clips **from a phone to the computer** over Wi-Fi. Use it when the
footage is already on the phone (saved there by DJI Mimo, edited, or shot on
the phone), or when the camera isn't supported by V1 Desktop.

```
  Camera ── DJI Mimo ──▶ Phone ── Offload app (or browser) ──▶ Receiver on the computer ──▶ ~/Movies/Offload
                              same Wi-Fi, resumable chunked upload
```

| Folder | What | Language |
| --- | --- | --- |
| [`ios/OsmoRelayApp/`](ios/OsmoRelayApp/) | iPhone app (iPhone only, iOS 16+), TestFlight-ready | SwiftUI |
| [`ios/OsmoRelayUploader/`](ios/OsmoRelayUploader/) | The upload library the iPhone app uses | Swift package |
| [`android/`](android/) | Android app (phones and tablets) | Kotlin |
| [`PROTOCOL.md`](PROTOCOL.md) | The wire protocol a receiver must implement | — |

**No receiver right now.** The Python receiver that ran on the computer was
removed on 2026-11-29; it's in git history at commit `4356712`. The
phone apps need a receiver that implements `PROTOCOL.md` before they can send
anything; the plan is to build it into the desktop app.

## Build and test

```bash
# iPhone
cd ios/OsmoRelayUploader && swift test                         # upload library
cd ios/OsmoRelayApp && xcodegen && open OsmoRelay.xcodeproj    # app (needs: brew install xcodegen)
TEAM_ID=YOURTEAMID ./ios/OsmoRelayApp/testflight.sh            # archive + upload (see TESTFLIGHT.md)

# Android
cd android && gradle test
```

## Connecting a phone

Once a receiver exists: scan its QR code in the app. Phone and computer must
be on the same Wi-Fi or the phone's hotspot. The Android app only talks HTTPS.
