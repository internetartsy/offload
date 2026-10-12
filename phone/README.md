# OsmoRelay Phone (V2)

Sends clips **from a phone to the computer** over Wi-Fi. Use it when the
footage is already on the phone (saved there by DJI Mimo, edited, or shot on
the phone), or when the camera isn't supported by V1 Desktop.

```
  Camera ── DJI Mimo ──▶ Phone ── OsmoRelay app (or browser) ──▶ Receiver on the computer ──▶ ~/Movies/OsmoRelay
                              same Wi-Fi, resumable chunked upload
```

| Folder | What | Language |
| --- | --- | --- |
| [`receiver/`](receiver/) | The computer side: pairing page with QR code, upload API, browser send page | Python |
| [`ios/OsmoRelayApp/`](ios/OsmoRelayApp/) | iPhone app (iPhone only, iOS 16+), TestFlight-ready | SwiftUI |
| [`ios/OsmoRelayUploader/`](ios/OsmoRelayUploader/) | The upload library the iPhone app uses | Swift package |
| [`android/`](android/) | Android app (phones and tablets) | Kotlin |
| [`PROTOCOL.md`](PROTOCOL.md) | The wire protocol all of them agree on | — |

The receiver is the source of truth for the protocol: change `PROTOCOL.md`,
`receiver/app.py`, the Swift `Uploader` and the Kotlin `Uploader` together.

## Run, build, test

```bash
# Receiver (computer)
cd receiver && sh install.sh && ./venv/bin/python desktop.py   # window with the pairing QR
./packaging/build.sh                                           # tests, then dist/OsmoRelay Receiver.app
./venv/bin/python -m pytest tests -q

# iPhone
cd ios/OsmoRelayUploader && swift test                         # upload library
cd ios/OsmoRelayApp && xcodegen && open OsmoRelay.xcodeproj    # app (needs: brew install xcodegen)
TEAM_ID=YOURTEAMID ./ios/OsmoRelayApp/testflight.sh            # archive + upload (see TESTFLIGHT.md)

# Android
cd android && gradle test
```

Interop check (the iPhone library against a real receiver):

```bash
OSMORELAY_TEST_URL=http://localhost:8787 OSMORELAY_TEST_TOKEN=<token> swift test --filter InteropTests
```

## Connecting a phone

Open the receiver → scan its QR code in the app (or open the link in the
phone's browser). Phone and computer must be on the same Wi-Fi or the phone's
hotspot. The Android app only talks HTTPS: start the receiver with
`OSMORELAY_TLS=1` and paste the certificate fingerprint it prints.
