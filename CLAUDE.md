# Offload — guide for Claude

One app, Offload, built from `desktop/`. V2's phone receiver runs inside it
as a hidden beta (Settings → Receive from phone, `desktop/phone_beta.py`), from
identical copies of `phone/receiver` files. Work inside one folder at a time;
read that folder's `CLAUDE.md` first.

| Version | Folder | Read |
| --- | --- | --- |
| V1 Desktop — camera → computer, no phone | `desktop/` | `desktop/CLAUDE.md`, skill `offload-desktop` |
| V2 Phone — phone apps → receiver on the computer | `phone/` | `phone/CLAUDE.md`, skill `offload-phone` |
| Rebuild — Tauri 2 + Rust + Svelte (`tauri` branch; steps 1–4 built, live camera test pending) | `desktop-tauri/` | `desktop-tauri/CLAUDE.md` |

## Rules that apply to both

1. **Shared code is copied, not imported.** `desktop.py`, `places.py`,
   `limits.py`, `install.sh`, `install.bat`, `templates/locked.html` exist in
   `desktop/` and `phone/receiver/` as identical copies, and so do the beta's
   `desktop/receiver.py` (= `phone/receiver/app.py`), `tls.py`,
   `templates/dashboard.html` and `templates/send.html`. Edit both the same way
   in the same change, then run `sh tools/check-shared.sh` (must print `same`
   for every file). Never let one copy drift.
2. **Never import across versions.** `desktop/` must not import from `phone/`
   or the reverse. A feature for one version stays in that folder.
3. **Tests must not touch the person's machine.** Each `tests/conftest.py`
   points settings, the save folder and (V2) the inbox at a temp dir, stubs
   real Bluetooth scans, and refuses `osascript`/`open`. A test once opened a
   real macOS folder picker mid-run and wrote files into the folder picked in
   it. Keep those fixtures autouse; never call real dialogs in tests.
4. **Footage is the person's data.** Never delete or overwrite files in a save
   folder (`~/Movies/Offload` or one they chose). Move leftovers to the
   Trash, and only ones you created.
5. **Don't close the running app** to rebuild; ask the person to quit it.
6. **No test data in the tree.** Captured camera file lists live once, in
   `desktop/tests/fixtures/osmosis/` (the Pocket 4 one is
   `desktop/camera/demo_manifest.bin`, which the demo camera also uses).

## Commits

Work on a branch; end commit messages with the attribution line the session
asks for.
