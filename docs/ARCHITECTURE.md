# Offload architecture

How one copy works, from Bluetooth to a file in the save folder, and why it is
built this way. The code is in `desktop/src-tauri/src/camera/`. Module and
command details are in [`desktop/CLAUDE.md`](../desktop/CLAUDE.md).

## Goal

Copy footage from a DJI Osmo camera to a Mac, Windows or Ubuntu computer with
no cable and no phone, without the copy ever going through the cloud, and
never change anything on the camera or overwrite anything in the save folder.
Paid plans can then send finished copies on to the person's own cloud
(`desktop/src-tauri/src/cloud/`, skill `cloud-backup`); that step only reads
the save folder.

## The pipeline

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

- **Protocol state machine:** `pairing.rs` unit tests, no radio.
- **File-list decoding:** golden tests against captured camera data in
  `fixtures/osmosis/`.
- **Whole job:** `tests/job.rs`, end to end against a simulated camera (UDP
  datalink + HTTP on localhost). Covers resume, skip, sort, disk guard, pause,
  stop, choose and a slow handshake.

Tests never touch the real Bluetooth radio, Wi-Fi, save folders or folder
pickers.
