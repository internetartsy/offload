# Offload architecture

The whole system first (what runs where, who holds which data and keys),
then how one copy works, from Bluetooth to a file in the save folder, and why
it is built this way. Module and command details are in
[`desktop/CLAUDE.md`](../desktop/CLAUDE.md).

## Goal

Copy footage from a DJI Osmo camera to a Mac, Windows or Ubuntu computer with
no cable and no phone, without the copy ever going through the cloud, and
never change anything on the camera or overwrite anything in the save folder.
Paid plans can then send finished copies on to the person's own cloud
(`desktop/src-tauri/src/cloud/`, skill `cloud-backup`); that step only reads
the save folder.

## System map

```
                         ┌──────────────────────── this computer ────────────────────────┐
  Camera ──Bluetooth────▶│ Offload app (desktop/)                                        │
  (DJI)  ──its Wi-Fi────▶│  Svelte screens ⇄ native.js ⇄ Tauri commands (lib.rs)         │
                         │   ├─ camera engine   src-tauri/src/camera/   copy → save folder│──▶ Save folder
                         │   ├─ cloud backup    src-tauri/src/cloud/    paid only ────────│──▶ Your cloud
                         │   ├─ licence check   src-tauri/src/license.rs (offline)        │   (WebDAV, S3,
                         │   └─ updater         tauri-plugin-updater                      │    folder/NAS)
                         └───────────▲───────────────────▲───────────────────▲───────────┘
                                     │ license key→token │ latest.json +     │
                                     │                   │ signed bundles    │
  Website (website/) ──buy──▶ Checkout Worker ──signed token──┘   offload-releases (public GitHub)
   pricing, download       website/api/checkout/                 ▲
                            ▲  ▲                                 │ v* tag: CI builds, signs, publishes
                 Stripe / Razorpay webhooks                     GitHub Actions (.github/workflows/build.yml)
```

| Part | Runs on | Talks to | Never |
| --- | --- | --- | --- |
| **Camera engine** | the computer | the camera only (Bluetooth, its Wi-Fi) | changes anything on the camera; overwrites in the save folder |
| **Cloud backup** | the computer | the person's own storage | moves or deletes local footage; runs without a paid licence |
| **Licence check** | the computer | nothing (offline signature check) | needs an account or a sign-in to use a plan |
| **Updater** | the computer | `offload-releases` | installs anything not signed with the updater key |
| **Checkout Worker** | Cloudflare | Stripe, Razorpay, Resend | holds footage; gives secrets to the website or the app |
| **Website** | Vercel | the two Workers | sees card details (the providers' pages take payment) |

### Data: where each thing lives

| Data | Where | Written by | Notes |
| --- | --- | --- | --- |
| Footage | the save folder | camera engine | the person's data: never overwritten or deleted |
| Copy ledger | `<save folder>/.osmorelay-copied.json` | camera engine | what was copied, with SHA-256 when verified |
| Settings | `<data>/settings.json` | app | save folder, recent folders, layout |
| Pairing identity | `<data>/pairing-identity` | app | the camera remembers its ✓ under it |
| Licence | `<data>/license.json` (`{token}`) | app (Activate) | verified offline; cached in memory until it changes or ends |
| Cloud destinations | `<data>/cloud-destinations.json` | app | no secrets in it |
| Cloud passwords / keys | OS keychain (`app.offload.desktop.cloud`) | app | never in files, logs or snapshots |
| Cloud ledger | `<data>/cloud-ledger.json` | cloud backup | uploads by content SHA-256 per destination; cached in memory |
| Upload queue | `<data>/cloud-queue.json` | cloud backup | lets an interrupted upload resume |
| Connection log | `<data>/logs/last-connection.log` | camera engine | Wi-Fi password withheld |
| Orders, licences, events | Worker KV `CHECKOUT` | checkout Worker | amount fixed server side per order |

`<data>` is `~/Library/Application Support/app.offload.desktop` on macOS.

### Keys: what proves what

| Key | Private half | Public half | Proves |
| --- | --- | --- | --- |
| Licence signing (Ed25519) | Worker secret `LICENSE_SIGNING_KEY`; maintainer copy `~/.offload/license-signing.key` | `license::PUBLIC_KEY` in the app | a licence token was issued by Offload's checkout |
| Updater signing (minisign) | CI secret `TAURI_SIGNING_PRIVATE_KEY`; maintainer copy `~/.tauri/offload-updater.key` | `plugins.updater.pubkey` in `tauri.conf.json` | an update bundle is Offload's |
| Apple Developer ID / Authenticode | CI secrets | — | the installer is from Offload (Gatekeeper, SmartScreen) |
| Stripe / Razorpay webhook secrets | Worker secrets | — | a "paid" message came from the provider |

Losing a private key: licences can't be issued (licence key) or installed
copies can never update again (updater key). Leaking one: someone else can
issue licences or ship "updates". Neither key belongs in the repo.

## Paid plan: from payment to unlocked feature

```
 website pricing ─POST /checkout─▶ Worker: price from plans.js, order stored (amount, currency, email)
       │                              └─▶ Stripe Checkout page  /  Razorpay order
       ▼
 buyer pays ─▶ provider ─signed webhook─▶ Worker: verify signature on the raw body
                                          → match the stored order (same amount and currency)
                                          → grant or extend the licence once (stacks from its end date)
                                          → email the licence key
 app: Activate (key) ─POST /licence─▶ Worker ─▶ signed token ─▶ app verifies offline, saves {token}
```

- **Verify once, cache in memory.** `license::current` checks the signature
  and end date, then serves the answer from memory until `license.json`
  changes or the plan ends.
- **Paid accounts only for cloud, checked in the engine.** Adding, editing,
  testing destinations and uploading all call `require_cloud_plan`; the free
  plan gets no cloud options. Removing a destination (and its saved password)
  is always allowed.
- **Ending mid-upload.** A running batch finishes; new ones are refused.
- **Development builds** skip the licence check so the feature can be built
  and tested; release builds never do.

## Cloud backup: saved once only

```
 finished copy ─▶ choose (whole session / categories / slow motion / files)
   ─▶ for each file: fingerprint (copy's SHA-256, else hashed once and cached)
        ├─ ledger says this destination has this content ─▶ skipped (no network)
        ├─ cloud already has the same size at that path  ─▶ skipped, recorded
        └─ upload in 8 MiB chunks ─▶ cloud reports same size back ─▶ done, recorded
```

One upload path (`target.rs`, on opendal) serves every destination: WebDAV
(Nextcloud, a NAS, your own server), S3-compatible (AWS, R2, MinIO) and a
folder. The batch runs on its own thread and saves its queue after every
change; stopping aborts the partial upload so nothing half-sent looks
complete. Rules and file map: skill `cloud-backup`.

## Updates

Installed copies read `latest.json` from the public `offload-releases` repo
at launch, every 6 hours and from "Check for updates". A newer version
downloads, its signature is checked against the updater public key, it
replaces the app in place and restarts, waiting while a copy runs. Settings,
pairing, licence and cloud data live outside the app, so they carry over. On
this Mac, `npm run update:local` does the same from a local build. Never
delete a copy of `Offload.app`: AppCleaner's SmartDelete then empties
`<data>` (root `CLAUDE.md` rule 5).

## The pipeline (one copy)

```
 Svelte UI ──commands/polling──▶ Tauri (lib.rs) ──▶ Offload job (job.rs)
                                                      │
   1 Pair ─────────── Bluetooth (ble.rs + pairing.rs) ┤  Wi-Fi name + password
   2 Join Wi-Fi ───── OS tools (wifi.rs) ─────────────┤  computer on 192.168.2.x
   3 Read the card ── UDP datalink (datalink.rs) ─────┤  file list: internal + SD
   4 Choose ───────── UI picks files ─────────────────┤
   5 Copy ─────────── HTTP with Range (http.rs) ──────┘  files in the save folder

 The Bluetooth link stays open from step 1 to the end: it keeps the
 camera's access point on.
```

| Step | What happens | Done when |
| --- | --- | --- |
| **1 Pair** | Subscribe to GATT `fff4`/`fff5`, open the session (`0x00/0x2B 04 00`), send `SetPairingPIN` (`0x07/0x45`) with this install's identity. The first time, the person taps ✓ on the camera (`0x07/0x46`). Then wake (`0x53/0x10`), check the Wi-Fi mode (`0x07/0x39`) and switch on the access point if needed (`0x07/0x48 00`). Read the SSID (`0x07/0x07`) and password (`0x07/0x0E`). | Both Wi-Fi details arrived |
| **2 Join Wi-Fi** | `networksetup` (macOS), `netsh` (Windows) or `nmcli` (Ubuntu) joins the camera's network. If the automatic join fails, the UI shows the name and password for a manual join. | The computer has a `192.168.2.x` address, or the camera answers on port 80 or 7001 |
| **3 Read the card** | TCP poke on 7001, then a handshake on UDP 9004 (or 10004, alternating). Register, enter playback, page through both stores' file lists. | Datalink handshake reply |
| **4 Choose** | The UI shows files with size, quality and store. Already-copied files are marked using the folder's ledger. | The person starts the download |
| **5 Copy** | `GET /v2?storage=N&path=…` on the camera's HTTP server, resuming cut transfers with `Range`. Write to a temporary name, then rename to the final one. Files can be paused, stopped and resumed. | All chosen files are copied or explicitly stopped |

Each copied file is recorded in `.osmorelay-copied.json` in the save folder,
so a later connection skips it even if the file was moved into a subfolder.
With the checksum pass on, the entry also carries the file's SHA-256.

### Folder layouts

`SortMode` in `job.rs` decides what is created inside the save folder:

| Mode | Result |
| --- | --- |
| `ByQuality` (default) | `4K 60fps Landscape/`, `Photos/` … |
| `ByDate` | `2026-10-14/` — one folder per shoot day |
| `ByDateAndQuality` | `2026-10-14/4K 60fps Landscape/` |
| `Flat` | everything straight in the save folder |

The day comes from the camera's own filename (`DJI_20261014…`). A file whose
name carries no date falls back to the quality folder rather than inventing
one. Changing the layout never moves files that are already saved.

### Verifying and card cleanup

`verify_checksum` (off by default) hashes the bytes **as they arrive** and
compares that digest with a hash of the file read back from disk, before the
`.part` file is renamed. Equal means the bytes the camera sent are the bytes
that were stored; only then is the digest written to the ledger and the file
shown as **Verified**. A mismatch throws the partial file away and fails that
attempt, so the normal retry loop fetches it again rather than keeping a file
known to be wrong.

A **resumed** copy starts mid-file, so no whole-file digest exists for it. It
is recorded as copied with no hash and is never shown as verified — the claim
is withheld rather than guessed. The pass costs about a second per gigabyte.

`cleanup_after_copy` (off by default) is the only setting that would modify
the camera. It runs only after a complete copy, and when verification is on
only for a file that was actually proved whole — a resumed copy, which cannot
be proved, is never a candidate for deletion. No brand implements the delete yet: `MediaSource::delete`
defaults to refusing, so the card keeps every file and the log says so. The
DUML delete command needs capture work on real hardware before it can be
filled in — guessing the bytes could damage a card.

## Key decisions

**The Bluetooth link is a lease, not a setup step.** A live Pocket 4 Pro
dropped its access point about 10 s after Bluetooth went away. So the link
stays open for the whole job, a keepalive (`0x00/0x2B 01 01`) goes out every
second, and if the camera drops the link after handing over Wi-Fi details,
Offload reconnects up to 5 times. Each reconnect re-sends the access-point
switch.

**"Joined" and "camera answers" are separate checks.** Being on the camera's
network is decided by the computer's address. Whether the camera answers is
decided by the datalink handshake, retried for up to 45 s. Earlier versions
probed TCP ports and re-joined while already joined. macOS then refused
(-3912) and the camera gave up.

**Each step checks before acting.** Retries never undo progress: no re-join
while on the network, no re-pair after approval.

**A per-install pairing identity.** A 32-character identity is minted once and
kept in the app data folder. The camera remembers its approval under it, so
the ✓ prompt appears only once per computer.

**Model quirks are data, not branches (partly done).** The Pocket 4 Pro
answers pairing status `8` (paired) or `9` (not yet), and reports Wi-Fi modes
`00 06` and `00 ff` when its access point is off. These are handled in
`pairing.rs`. A per-model profile in `models.rs` is the planned home for them.

**Stable signing in development.** macOS stores Bluetooth and Local Network
permission against the app's code signature. Ad-hoc signatures change on
every build, and macOS then blocks the new build's local-network traffic
without telling anyone. `desktop/scripts/sign-local.sh` signs with a
self-signed "Offload Local Dev" identity so permissions survive rebuilds.
Releases use a Developer ID (see [`RELEASE.md`](RELEASE.md)).

## Diagnosing a failed connection

1. Read `~/Library/Application Support/app.offload.desktop/logs/last-connection.log`
   (also shown under "Show technical log" in the app). It has one line per
   protocol step and the raw bytes of each Bluetooth reply; the Wi-Fi password
   is withheld.
2. Find the last step that worked in the table above.
3. If step 3 fails with "No route to host", check whether it's the camera or a
   macOS permission. While Offload holds the camera's Wi-Fi, run
   `cargo run --example probe_camera` in `desktop/src-tauri`. If Terminal lists
   the files, the camera is fine: re-sign the build and allow Local Network.

## Dependency advisories

`cargo audit` (Rust) and `npm audit` (both npm trees) run as their own CI
job on every push, so a newly published advisory shows up as a red check
rather than waiting for someone to think of scanning.

Two Rust warnings are accepted in `desktop/src-tauri/.cargo/audit.toml`,
each with the reason written next to it: `proc-macro-error` (unmaintained,
build-time only) and `glib` (unsoundness in an iterator the engine never
calls). Both arrive through Tauri's Linux GTK backend and are absent from
the macOS and Windows builds entirely; `cargo update` confirms no newer
compatible release exists. They are listed one by one rather than muted as
a class, so anything else still fails the job.

The app ships no npm runtime dependencies, so an npm finding is always in
the build toolchain. That still matters: the Vite dev server runs on a
developer's own machine, and several Vite advisories are reachable by
anyone who can connect to it. Both Vite configs therefore bind the dev
server to the loopback address.

## Tests

The app (Rust, `cd desktop/src-tauri && cargo test`):

- **Protocol state machine:** `pairing.rs` unit tests, no radio.
- **File-list decoding:** golden tests against captured camera data in
  `fixtures/osmosis/`.
- **Whole job:** `tests/job.rs`, end to end against a simulated camera (UDP
  datalink + HTTP on localhost). Covers resume, skip, sort, disk guard, pause,
  stop, choose and a slow handshake.

- **Cloud backup:** destinations, the upload path against memory and a
  temp folder, the queue (verify, skip, resume, cancel), the ledger (saved
  once only, renamed content, other destinations, restart), and
  `tests/cloud.rs` end to end: simulated camera → copy → upload.
- **Licences:** tokens signed by the checkout Worker's own code
  (`fixtures/license/tokens.json`) verify; expired, tampered and foreign-key
  tokens are refused; the memory cache follows the file and the end date.

The Workers (Node, no network): `node --test website/api/download-link.test.mjs
website/api/checkout/checkout.test.mjs` with fake providers and real
signatures (forged, stale, wrong-amount and repeated webhooks).

Tests never touch the real Bluetooth radio, Wi-Fi, save folders, folder
pickers, keychain, clouds or payment providers.
