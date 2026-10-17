---
name: cloud-backup
description: Rules and map for Offload's paid Cloud Backup (desktop/src-tauri/src/cloud, CloudPanel.svelte). Use when adding a cloud provider (Google Drive, Dropbox, OneDrive), changing uploads, destinations, the plan check, share links, or anything that touches users' cloud credentials.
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
3. **Done means verified.** A file counts as uploaded only when the cloud
   reports the same size back (`queue.rs`). A size mismatch is an error and the
   file is sent again next time. A file already in the cloud at the same size
   is `skipped`, not re-sent.
4. **Secrets live in the OS keychain** (`config::Keychain`, service
   `app.offload.desktop.cloud`, account = destination id). Never put a
   password, secret key or OAuth token in `cloud-destinations.json`,
   `settings.json`, the connection log, a snapshot sent to the window, or a
   test fixture. Snapshots expose only `has_secret`.
5. **Paid only, checked in the engine.** `cloud_start` and
   `cloud_resume_interrupted` call `require_cloud_plan`; the UI's lock is a
   courtesy, not the check. `cloud::plan` lets debug builds through; release
   builds need a license token in `<data>/license.json`, Ed25519-signed by the
   checkout Worker and checked offline against `license::PUBLIC_KEY`
   (`src-tauri/src/license.rs`). Don't widen it.
   A license that ends mid-upload lets the running batch finish; new uploads
   are refused (the check runs when a batch starts or resumes).
6. **Background and resumable.** One batch at a time, on its own thread,
   saved to `<data>/cloud-queue.json` after every change. A file interrupted
   mid-upload restarts from zero (aborted, never left looking complete).
7. **Tests never touch real clouds or the keychain.** Use
   `OpendalTarget::memory()`, a `Kind::Folder` in a temp dir, and
   `MemorySecrets`.

## Map

| Piece | File |
| --- | --- |
| Destinations (WebDAV, S3, Folder), validation, keychain | `src-tauri/src/cloud/config.rs` |
| One upload path for every destination (opendal), progress, stop, `check()` | `src-tauri/src/cloud/target.rs` |
| Background batch, verify, skip, resume, snapshot | `src-tauri/src/cloud/queue.rs` |
| What to send (`Selection`, `choose`, `remote_path`), plan check | `src-tauri/src/cloud/mod.rs` |
| Tauri commands `cloud_*` | `src-tauri/src/lib.rs` |
| Window calls | `src/lib/native.js` (`cloud*`, `chooseCloudFolder`) |
| Panel under a finished copy | `src/lib/components/offload/CloudPanel.svelte` |
| End to end (stand-in camera → folder destination) | `src-tauri/tests/cloud.rs` |

## Adding a provider (e.g. Google Drive)

1. Add a `Kind` variant with only non-secret fields; validate it.
2. Build its opendal service in `target::open` (opendal has `services-gdrive`,
   `services-dropbox`, `services-onedrive`); add the cargo feature.
3. OAuth: browser sign-in with PKCE and a loopback redirect; store the
   refresh token in the keychain; the client ID belongs to the app owner's
   Google Cloud project, never a personal one checked into the repo.
4. Add a tab in `CloudPanel.svelte`, then tests with a memory target.
5. Run `cargo test` (all) and `npm run build` from `desktop/`.

## Don't

- Don't add a "delete from computer after upload" option without the owner
  asking for it explicitly.
- Don't log full URLs that carry tokens or signed query strings.
- Don't call the network from tests.
