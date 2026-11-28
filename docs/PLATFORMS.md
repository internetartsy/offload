# Cameras and platforms

Which cameras Offload reads, which devices it runs on, and what is still being
built. The code that decides each answer is named beside it, so this file and
the app cannot drift apart:

| Answer | Code |
| --- | --- |
| Which camera, which route | `desktop/src-tauri/src/camera/support.rs` (`catalogue`) |
| DJI wire details (model ids, datalink ports) | `desktop/src-tauri/src/camera/models.rs` |
| What a platform can do | `desktop/src-tauri/src/camera/host.rs` |
| Which tablet, how wide | `desktop/src/lib/tablets.js` |

## Cameras

Three routes. **Direct** is Bluetooth pairing then the camera's own Wi-Fi, all
inside Offload. **Phone** is the camera's own app saving to a phone and the
Offload phone app sending it on (not built: the phone apps were removed on 2026-11-29). **Planned** means a driver is being
written.

### DJI Osmo — direct

Every body in `models.rs`. "Tested" means Offload has copied from that body on
real hardware (the Osmosis project's verified list, plus the Pocket 4 Pro test
on 2026-10-13); the rest decode the same adverts and speak the same protocol
but nobody has run a copy on one yet.

| Body | Model id | Tested | Notes |
| --- | --- | --- | --- |
| Osmo Pocket 4 Pro | `0x0022` | yes | The live test camera. Advertises in the newer product-type format. |
| Osmo Pocket 4 | `0x0021` | yes | |
| Osmo Pocket 3 | `0x0020` | yes | Single SD card slot (`single_sd`). |
| Osmo Action 6 | `0x0018` | yes | |
| Osmo Action 5 Pro | `0x0015` | yes | Also sold rebadged as Xtra; datalink moves to port 10004. |
| Osmo Action 4 | `0x0014` | yes | |
| Osmo Nano | `0x0019` | yes | |
| Osmo Action 3 | `0x0012` | no | |
| Osmo Action 2 | `0x0010` | no | |

Both advert formats are decoded: the classic `u16` at bytes 0–1, and the
16-bit product type at bytes 10–11 that the Pocket 4 Pro uses. A body whose
port is unknown gets a second try on the other datalink profile
(`CameraModel::alternate`).

### DJI Osmo — not direct

| Body | Why |
| --- | --- |
| Osmo 360 (`0x0017`) | Pairs and hands over Wi-Fi credentials, but the access point never comes up for a third-party client. Phone route. |

Two loose ends in the DJI decoder, both visible in `models.rs`:

- Product type `40` maps to model id `0x0006`, and no body in `models()` has
  that id — so a camera advertising it is named "Unknown DJI device". Which
  body it is has not been established; it predates the Action 2.
- Older bodies (the 2019 Osmo Action, Osmo Pocket 1 and 2) have no captured
  advert, so no id is claimed for them. Guessing one would make the picker
  lie, so they are simply unknown.

### Insta360 — phone route

Insta360 publishes its camera interface only through the
[Insta360 Camera SDK](https://www.insta360.com/sdk/home), which has to be
applied for and approved before the downloads open; there is no documented
third-party Wi-Fi HTTP API for the current bodies. So Offload names these
cameras in the picker and says to use the phone route, rather than leaving
them out of the list:

| Body |
| --- |
| Insta360 X5 |
| Insta360 X4 |
| Insta360 X3 |
| Insta360 Ace Pro 2 |
| Insta360 Ace Pro |
| Insta360 ONE X2 |
| Insta360 GO Ultra |
| Insta360 GO 3S |
| Insta360 Luna Ultra |

Matched on the advertised Bluetooth name (`support::insta360_from_name`): no
manufacturer-data capture exists for an Insta360 body yet, so the name is all
there is to go on. Capturing one advert per body would let them be recognised
the way DJI's are. For the GO Ultra, GO 3S and Luna Ultra even the name is a
guess: if one advertises without "Insta360" in its name, it is listed here
but not recognised in the scan.

**Under evaluation, not started:** a direct Insta360 driver. It needs the SDK
application approved first, and the SDK is Android/iOS native, not a wire
protocol — so unlike DJI it would not be a Rust port. Worth deciding only
after the tablet builds ship, since that is where the SDK runs. Newer bodies
(the X6) appear in Insta360's own SDK release notes and need confirming before
they go in the table above.

### GoPro — planned

HERO13, HERO12, HERO11, HERO10 and HERO9 Black, on GoPro's published
[Open GoPro](https://gopro.github.io/OpenGoPro/) interface. Unlike Insta360
this is a documented protocol, so it ports the way DJI's did. The driver is
built (`core/src/camera/gopro.rs`, `gopro_ble.rs`, #44) and tested against a
stand-in GoPro, but **off by default** (`experimental_gopro`) and not yet run
on a real camera, so these stay "planned".

### Canon — planned

PowerShot V10, on Canon's published
[Camera Control API](https://developercommunity.usa.canon.com/s/article/CCAPI-Supported-Cameras)
(CCAPI, 2.4 GHz Wi-Fi). The Wi-Fi-only driver is built
(`core/src/camera/wifi_cam.rs`, #52) and copies a whole card from a stand-in
CCAPI camera in the tests, but it hasn't copied from a real V10, so it stays
"planned" and nothing in the app offers it yet. CCAPI has to be activated on
the camera first (Canon's developer programme). Check one with
`examples/probe_wifi_camera.rs`.

### Everything else — phone route

No driver needed: the phone app sends whatever the camera's own app saved.
None of these is recognised in the Bluetooth scan; the table answers "does my
camera work" for the window and this page.

| Vendor | Bodies |
| --- | --- |
| Hover | Air X1, Air Versa |
| AKASO | Brave 8; other AKASO cameras |
| SJCAM | SJ4000 Air, C400, C300; other SJCAM cameras |
| IZI | One Pro, IRIS |
| Digitek | GoCAM DAC-101 |
| Feiyu | Pocket 3 |
| Ordro | M5 |
| FIMI | Xiaomi FIMI Palm 2, FIMI Palm |
| Sony | Sony cameras |

The phone route itself is not in Offload 2.0: there's no phone app or receiver in the repo.

## Platforms

One Rust engine and one Svelte window serve all five. They differ in three
places and no others, which is why `host.rs` is short:

| | macOS | Windows 10/11 | Ubuntu 22.04+ | iPadOS 16+ | Android 8+ |
| --- | --- | --- | --- | --- | --- |
| Framework | Tauri 2 | Tauri 2 | Tauri 2 | Tauri 2 (iOS target) | Tauri 2 (Android target) |
| Bluetooth | btleplug | btleplug | btleplug | btleplug | btleplug |
| Joins the camera's Wi-Fi | `networksetup` | `netsh wlan` | `nmcli` | native, **to build** | native, **to build** |
| Save folder | any | any | any | app folder | app folder |
| Copied from a real camera | yes | not yet | not yet | not yet | not yet |
| Build | `npm run package` | `npm run build:windows` | `npm run build:linux` | `npm run ios:build` | `npm run android:build` |

Nothing in the camera protocol, the datalink, the resumable HTTP copy or the
transfer job is platform-specific: btleplug covers all five backends and
sockets are sockets.

### Mac and Windows

Both are Tauri 2 targets already in the tree; no second framework is involved.
What was missing for Windows and is now in:

- `npm run build:windows` builds the NSIS and MSI installers natively
  (`scripts/build-in-docker.sh` cross-builds the NSIS one from a Mac).
- A new install defaults to `%USERPROFILE%\Videos\Offload`, not `~/Movies`,
  which only exists on macOS (`places::default_destination`).

Still open on Windows: nobody has run a copy from a camera on it. The Wi-Fi
join writes a WPA2 profile and calls `netsh wlan connect`, which is covered by
unit tests but not by hardware.

### iPad and Android tablets

Tauri 2 builds for both: `npm run ios:init` / `android:init` generate the
Xcode and Gradle projects under `src-tauri/gen/` (not committed), then
`ios:dev` / `android:dev` run on a device. iOS needs a Mac with Xcode and an
Apple team id; Android needs the SDK and NDK.

What already works on a tablet, unchanged: the Bluetooth scan and pairing
(btleplug has iOS and Android backends), the UDP datalink, the media list, the
resumable copy, the ledger, and the whole interface — which now follows the
room it has rather than the device it is on (below).

What is left, and it is the only thing between here and a shipping tablet
build:

1. **Joining the camera's Wi-Fi from inside the app.** No tablet has a command
   for it; only the OS can, with `NEHotspotConfiguration` on iPadOS and
   `WifiNetworkSpecifier` on Android. That is a Tauri mobile plugin with a
   Swift and a Kotlin side. Until it exists the job falls through to the manual
   join it already has for a refused desktop join: Offload shows the network
   and password, the person taps it in Settings, and the copy carries on by
   itself (`host::Join::Native`, `wifi::join`). On Android the plugin will also
   have to bind the process to the camera's network
   (`ConnectivityManager.bindProcessToNetwork`), or the sockets keep going out
   over mobile data.
2. **Bluetooth on Android** needs btleplug handed the JNI environment at
   startup (`btleplug::platform::init`) and its droidplug classes in the APK.
3. **The save folder.** A tablet has no arbitrary path to pick, so a copy lands
   in the app's own folder — visible in Files on iPadOS, and exported to the
   gallery and Downloads on Android. `host::SaveTo::AppFolder` is the flag;
   `SaveFolder.svelte` still offers a picker and should hide it there.
4. **Store paperwork**: an Apple team id and App Store Connect entry, a Play
   Console entry, and the two permission strings (`NSBluetoothAlwaysUsageDescription`
   and `NSLocalNetworkUsageDescription` for iPadOS; `BLUETOOTH_SCAN`,
   `BLUETOOTH_CONNECT` and `ACCESS_FINE_LOCATION` for Android).

### Tablet sizes

Offload lays out by the room the window has, not by the device it runs on, so
an 11" iPad upright and a half-width desktop window get the same single column
and the same iPad on its side gets the same layout as a MacBook. Three
layouts: `wide` goes by the window's **width**, so any tablet on its side gets
the full layout, and below that the choice goes by the **shorter** side, so a
narrow split view stays `compact` whichever way the tablet is held
(`src/lib/tablets.js`, `src/lib/layout.svelte.js`):

| Layout | From | What it is |
| --- | --- | --- |
| `compact` | under 600 | A phone, or a tablet in a narrow split view. One column, nothing optional. |
| `regular` | 600 | A tablet upright. One column, tablet-sized tap targets. |
| `wide` | 1024 | A tablet on its side, or any desktop window. The full layout. |

The width is in CSS pixels — points on iPadOS, dp on Android — not the panel's
pixel count: a 2360 × 1640 panel at 2× is an 1180 × 820 window. Upright sizes
of the iPads Offload is laid out for:

| iPad | Points, upright | Layout upright | On its side |
| --- | --- | --- | --- |
| iPad Pro 13" | 1032 × 1376 | wide | wide |
| iPad Pro 12.9" | 1024 × 1366 | wide | wide |
| iPad Air 13" | 1024 × 1366 | wide | wide |
| iPad Pro 11" | 834 × 1210 | regular | wide |
| iPad Air 11" | 820 × 1180 | regular | wide |
| iPad (10th gen and later) | 820 × 1180 | regular | wide |
| iPad (9th gen) | 810 × 1080 | regular | wide |
| iPad mini 8.3" | 744 × 1133 | regular | wide |

Android reports a tablet's size as its smallest width in dp, which is also how
its own resource buckets work, and panels of the same inch size differ in
density — so the bucket is the honest unit:

| Bucket | Size | Examples |
| --- | --- | --- |
| `sw840dp` | 12–15" | Galaxy Tab S9/S10 Ultra, Pixel Tablet on its side |
| `sw720dp` | 10–11" | Galaxy Tab S9/S10, Pixel Tablet, Lenovo Tab P12 |
| `sw600dp` | 7–9" | Galaxy Tab A9, Lenovo Tab M9 |

Below `sw600dp` the device is a phone, and a phone app (none exists now) would be the
right one. Tap targets follow each platform's own floor — 44 pt on iPadOS,
48 dp on Android — set once as `--tap` and applied to every control and list
row in the `compact` and `regular` layouts; a desktop window keeps its tighter
rows, where a mouse needs no minimum. The layout also keeps clear of the
status bar, the rounded corners and the home indicator
(`viewport-fit=cover` plus the `safe-*` classes in `app.css`).

## What the website claims

The site is its own repo now
([`offload-site`](https://github.com/internetartsy/offload-site), copy in
`src/lib/content.js`), so the two can drift. It carries its own guard against
that: `claims.json` records what this repo ships and `npm run check:claims`
fails the site's CI when the copy claims more, with iPad, iPadOS and Android
tablet named as not shipped so no page can offer them.

Against this tree that is right. Windows and Ubuntu build and run but have not
copied from a camera. The tablet builds are not generated at all yet: the
engine and the interface are ready for them, the native Wi-Fi join is not, so
nothing is downloadable and the site must not say otherwise. The table above is
what the code supports; when a platform here starts shipping, `claims.json`
changes in the other repo too.
