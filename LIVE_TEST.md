# Live test: Osmo Pocket 4 Pro → Mac, no phone

What this build does: pairs with the camera over Bluetooth, gets its Wi-Fi
name and password from it, puts the Mac on the camera's Wi-Fi, reads the card,
and copies every file that is not already on the Mac. It only reads; nothing
on the camera is changed or deleted.

## Before you start

1. **Build the app** (Bluetooth only works in the packaged app on macOS):
   ```bash
   ./packaging/build.sh
   open dist/OsmoRelay.app
   ```
2. The camera must have been **activated once in DJI Mimo** — an unactivated
   camera has no Wi-Fi to join.
3. **Close DJI Mimo** on your phone (or turn the phone's Bluetooth off). A
   camera talks to one app at a time.
4. Charge the camera; Wi-Fi transfers drain it.

## The run

1. Open OsmoRelay → **Find my camera**. Wake the camera's screen if it does not appear.
2. **Connect** next to *Osmo Pocket 4 Pro*.
3. macOS asks once to allow **Bluetooth** and **Local Network** — allow both.
4. First time only: the camera asks to trust the connection — **tap ✓ on its screen**.
5. The Mac joins the camera's Wi-Fi (your normal Wi-Fi drops while it copies).
   If macOS refuses, the app shows the network and password; join it from the
   Wi-Fi menu and it carries on.
6. Watch the files copy. Run it again afterwards: it should say every file is
   **Already here** and copy nothing.

Afterwards, pick your usual network from the Wi-Fi menu if the Mac does not
rejoin it by itself.

## Try the flow without the camera

The **Demo camera** row runs the whole flow against a built-in stand-in
(real Pocket 4 file list, small fake files). It works from source too:
`python desktop.py`.

## What to report

Open **Show technical log → Copy log** and send it, plus:

| Check | Expected |
| --- | --- |
| Camera shows up in the list | "Osmo Pocket 4 Pro · Tested" |
| First connect | ✓ prompt on the camera, then "Paired · network OsmoPocket4P-…" |
| Wi-Fi step | "On OsmoPocket4P-…" within ~30 s |
| Read the card | Number of files matches the camera's playback screen |
| Copy | Files open in QuickTime; sizes match the card |
| Second run | Everything "Already here" |

### Known risks for this camera

- The protocol is reverse-engineered (Osmosis). The Pocket 4 Pro is marked
  verified there, but one tester's camera dropped its Wi-Fi after 43 MB. If
  that happens here, the app resumes the file on the next connect; the log line
  `cut at … bytes` shows where.
- Very large cards: the list is read 45 files per page per store; a page that
  never finishes shows as `listed N files over M page(s)` in the log.
- Set `OSMORELAY_BLE_KEEPALIVE=1` before launching to send Mimo's 1 Hz
  Bluetooth keep-alive if the camera drops Bluetooth mid-copy.
