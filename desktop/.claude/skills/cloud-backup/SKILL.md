---
name: cloud-backup
description: Rules and map for Offload's paid Cloud Backup (desktop/src-tauri/core/src/cloud, CloudPanel.svelte). Use when adding a cloud provider (Google Drive, Dropbox, OneDrive), changing uploads, destinations, the plan check, share links, or anything that touches users' cloud credentials.
---

# Offload Cloud Backup

After a copy from the camera finishes, paid plans can send chosen files on to
the person's own cloud. The copy on their computer stays the source of truth.

## Rules that always hold

1. **Read-only on footage.** Upload code only reads files in the save folder.
   Never move, rename, delete or overwrite a local file, and never "free up
   space" after an upload. (`CLAUDE.md` rule 3.)
2. **Only finished copies.** Offer files whose transfer status is `done` and
   that are still on disk (`cloud::choose`). Never upload a partial `.part`.
3. **Done means verified; saved once only.** A file counts as uploaded only
   when the cloud reports the same size back (`queue.rs`). Every upload is
   recorded by content (SHA-256) per destination in `<data>/cloud-ledger.json`
   (`ledger.rs`, kept in memory after the first read): content a destination
   already has is `skipped` without a network call, even under another name
   or folder. Fingerprints come from the copy's own verification
   (`.osmorelay-copied.json` in the save folder) when it has one; otherwise a
   file is hashed once and cached by size and time. Removing a destination
   forgets its records.
4. **Secrets live in the OS keychain** (`config::Keychain`, service
   `app.offload.desktop.cloud`, account = destination id). Never put a
   password, secret key or OAuth token in `cloud-destinations.json`,
   `settings.json`, the connection log, a snapshot sent to the window, or a
   test fixture. Snapshots expose only `has_secret`.
5. **Paid accounts only, no free tier, checked in the engine.** Adding,
   editing, testing destinations and uploading all call `require_cloud_plan`
   (`cloud_save_destination`, `cloud_test_destination`, `cloud_start`,
   `cloud_resume_interrupted`); on the free plan `cloud_state` returns no
   destinations. Only removing one (and its keychain secret) is always
   allowed. The UI's lock is a courtesy, not the check. The license is
   verified once and cached in memory until `license.json` changes or the
   plan ends (`license::current`). `cloud::plan` lets debug builds through; release
   builds need a license token in `<data>/license.json`, Ed25519-signed by the
   checkout Worker and checked offline against `license::PUBLIC_KEY`
   (`src-tauri/core/src/license.rs`). Don't widen it.
   A license that ends mid-upload lets the running batch finish; new uploads
   are refused (the check runs when a batch starts or resumes).
6. **Background and resumable.** One batch at a time, on its own thread,
   saved to `<data>/cloud-queue.json` after every change. A file interrupted
   mid-upload restarts from zero (aborted, never left looking complete).
7. **Tests never touch real clouds or the keychain.** Use
   `OpendalTarget::memory()`, a `Kind::Folder` in a temp dir,
   `MemorySecrets`, and for Google Drive the stand-in on localhost
   (`core/tests/support/fake_drive.rs`).

## Map

| Piece | File |
| --- | --- |
| Destinations (WebDAV, S3, Folder, Google Drive), validation, keychain | `src-tauri/core/src/cloud/config.rs` |
| `CloudTarget` (upload, size, `check()`) and the opendal destinations | `src-tauri/core/src/cloud/target.rs` |
| Google Drive: sign-in (PKCE, loopback), resumable uploads | `src-tauri/core/src/cloud/gdrive.rs` |
| Background batch, verify, skip, resume, snapshot | `src-tauri/core/src/cloud/queue.rs` |
| What to send (`Selection`, `choose`, `remote_path`), plan check | `src-tauri/core/src/cloud/mod.rs` |
| Tauri commands `cloud_*` | `src-tauri/src/lib.rs` |
| Window calls | `src/lib/native.js` (`cloud*`, `chooseCloudFolder`) |
| Panel under a finished copy | `src/lib/components/offload/CloudPanel.svelte` |
| End to end (stand-in camera → folder destination) | `src-tauri/core/tests/cloud.rs` |
| Google Drive end to end (stand-in Drive) | `src-tauri/core/tests/gdrive.rs` |

## Adding a provider (e.g. Google Drive)

1. Add a `Kind` variant with only non-secret fields; validate it.
2. Build its target in `target::open`: an opendal service when one fits,
   otherwise its own `CloudTarget` (Google Drive is its own, `gdrive.rs`:
   opendal's has Google's addresses built in, so it can't be tested against
   a stand-in, and it sends each file in one request).
3. OAuth: browser sign-in with PKCE and a loopback redirect; store the
   refresh token in the keychain; the client ID belongs to the app owner's
   Google Cloud project, never a personal one checked into the repo.
4. Add it to the form in `CloudDestinations.svelte` (shared by the panel and
   Settings), then tests with a memory target or a localhost stand-in.
5. Run `cargo test` (all) and `npm run build` from `desktop/`.

## Don't

- Don't add a "delete from computer after upload" option without the owner
  asking for it explicitly.
- Don't log full URLs that carry tokens or signed query strings.
- Don't call the network from tests.
