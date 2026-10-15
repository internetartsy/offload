# AGENTS.md — Offload

DJI footage → computer over the camera's own Wi-Fi. `desktop/` is the product
(Tauri 2 + Rust + Svelte 5); `phone/` and `website/` ship independently.

Deeper guides already exist and should be read before working in a folder:
`CLAUDE.md`, `desktop/CLAUDE.md`, `phone/CLAUDE.md`, `docs/ARCHITECTURE.md`,
`docs/RELEASE.md`, `website/api/README.md`.

## Environment

- **Node is nvm-managed and absent from `PATH` in non-login shells.** CI uses
  Node 24. Prefix commands:
  `export PATH="$HOME/.nvm/versions/node/v24.9.0/bin:$PATH"`
- macOS only; `rustc`/`cargo` come from Homebrew, no `rust-toolchain` file.
- Run Rust commands from `desktop/src-tauri`, not `desktop/`.

## Commands

| Task | Command |
| --- | --- |
| Rust tests (all 66) | `cd desktop/src-tauri && cargo test` |
| One Rust test | `cargo test --lib <substring>` or `cargo test --test job <substring>` |
| Dependency advisories | `cd desktop/src-tauri && cargo audit` |
| Website build | `cd website && npm run build` |
| **Download-email Worker tests** | `node --test website/api/download-link.test.mjs` |
| Package the app | `cd desktop && npm run tauri build -- --bundles app` then `sh scripts/sign-local.sh` |

- `tests/job.rs` takes ~45 s. Expect it.
- The Worker's 7 tests are in **no npm script and not in CI** — run them by hand.

## CI traps

- **GitHub Actions is billing-blocked on this account.** Every run fails
  instantly with *"recent account payments have failed or your spending limit
  needs to be increased"*. Red CI here is not your change.
- CI = `cargo test` (3-OS matrix), `cargo audit`, `npm audit --audit-level=moderate`
  (desktop + website), `phone/receiver` pytest. Nothing else.
- `cargo audit` fails on any advisory **not** listed in
  `desktop/src-tauri/.cargo/audit.toml`. That file sets
  `informational_warnings = ["unmaintained","unsound","notice"]`, so even an
  unmaintained-crate notice fails CI. Adding an ignore needs a comment saying why.
- A `v*` tag run refuses to publish unless `APPLE_*` + `WINDOWS_CERTIFICATE`
  secrets exist; the repo has none. Releases also assume a public repo.

## Testing hardware

- **Never** exercise a real camera, folder picker, Bluetooth radio or network
  join from a test. `tests/job.rs` drives the whole job against a simulator
  (`tests/support/simulator.rs`); `tests/golden.rs` checks
  `src-tauri/fixtures/osmosis/*.bin` against `.golden.txt`.
- `cargo run --example dump_manifest -- <capture.bin>` compares a decode field
  by field against Python. `cargo run --example probe_camera` lists files from
  the terminal while the app holds the camera's Wi-Fi.
- Camera failure log: `~/Library/Application Support/app.offload.desktop/logs/last-connection.log`.
  Decode any hex frame with the layout in `src-tauri/src/camera/duml.rs`
  (payload starts at byte 11; flags byte 8, cmd_set 9, cmd_id 10).

## macOS signing — the app is unusable unsigned

macOS ties Bluetooth and Local Network permission to the **signature**. An
ad-hoc build gets a new signature every build, so permission resets and macOS
silently blocks camera traffic (`No route to host`, os error 65). This looks
exactly like a card-read bug.

- Bluetooth is refused outside a packaged `.app`; `npm run tauri dev` is killed
  by macOS. Only `target/release/bundle/macos/Offload.app` can see a camera.
- Sign with the self-signed **`Offload Local Dev`** identity in the login
  keychain (`sh scripts/sign-local.sh`).
- **Re-minting that cert:** OpenSSL 3's PKCS#12 defaults are unreadable by macOS
  Security (`MAC verification failed`). You need
  `-macalg sha1 -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES` on `openssl pkcs12 -export`.
- **A stale second cert with the same CN breaks signing.** `codesign` reports
  `ambiguous`, `set -e` aborts `sign-local.sh`, and the app silently stays
  ad-hoc. Check `security find-identity -p codesigning -v` shows exactly one.
- The install is replaced **in place**: never move `/Applications/Offload.app`
  to the Trash (AppCleaner's SmartDelete wipes its settings).
- `sign-local.sh` also runs `lsregister -u` so the build output stays out of
  Launch Services. Stale LS records keep offering phantom duplicate "Offload"
  apps in Open With long after the files are deleted — purge with
  `lsregister -u <path>`.
- A stuck Bluetooth prompt: `tccutil reset BluetoothAlways app.offload.desktop`.

## Protocol facts worth not re-deriving

- Pairing status `8` = already paired, `9` = not yet approved.
- Wi-Fi mode `00 00` = the camera's own access point (what we need). `00 01` =
  joined elsewhere; `00 06` / `00 ff` = access point **down**. Switch with
  `0x07/0x48 00`.
- **The SSID/password getters stay silent while the AP is down**, so a dropped
  `0x48` (written `WithoutResponse`) produces no reply and no error. There is
  now a 45 s give-up (`NO_WIFI_DETAILS_AFTER` in `camera/ble.rs`) that reports
  the mode instead of hanging; `MAX_AP_SWITCH` bounds the retries.
- The Bluetooth link is the lease on the access point: keepalive
  `0x00/0x2B 01 01` about once a second, or the camera ignores the getters.

## Shipping

- Version is repeated in **four** places and must agree: `desktop/package.json`,
  `desktop/src-tauri/Cargo.toml`, `desktop/src-tauri/tauri.conf.json`, and
  `website/src/lib/content.js` → `downloads.version`.
- `downloads.mailEndpoint` / `turnstileSiteKey` are `null`, so the download form
  reads "Email delivery isn't switched on yet". The Worker fails closed — an
  unconfigured secret returns 503 rather than sending.
- Website copy lives entirely in `website/src/lib/content.js`; components only
  lay it out. Add copy there, not in a `.svelte` file.
- Work on a branch; `main` holds released code. The `python` branch is the
  retired 1.1.1 Python app — don't revive it on `main`.
- Never delete or overwrite files in a save folder (`~/Movies/Offload`).
  Copies never overwrite: a clash gets `-1`, `-2`, …
