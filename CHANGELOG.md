# Changelog

Every pull request adds one dated entry here, newest first, in the same PR.
An entry says what changed for the person using Offload (or for whoever works
on the repo), the PR number, and the milestone it belongs to. Dates are
`YYYY-MM-DD`, the day the PR was opened. When a PR changes before it merges,
update its entry rather than adding a second one.

Milestones: [Launch](https://github.com/internetartsy/offload/milestone/1) ·
[After launch](https://github.com/internetartsy/offload/milestone/2)

## Unreleased

### 2026-12-31 — Licence keys checked with offload.live, with offline days (#114)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`
- Activate in Settings → Billing now turns the key on for this computer at offload.live, which keeps the list of licences and the computers each is on (2 per licence for now). When every computer is in use, the window says so. When offload.live can't answer for a key, the app asks the checkout service as before.
- Offline, a plan keeps working for 14 days after its last check (a placeholder), then the paid features wait until the computer is online again. The plan itself isn't touched, and the daily check renews it by itself.
- A licence copied from another computer doesn't work here; entering the key turns it on here.
- New: **Turn off on this computer** in Settings → Billing frees the computer's place, so the key can be used on another one. It needs the internet.
- offload.live is told the install id, a hash of the computer's id, the operating system and the app version, never the computer's name.

### 2026-12-25 — Camera list trimmed to the cameras that really copy (#109)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `fix`
- The DJI list now holds only the seven Osmo bodies known to copy over Wi-Fi on a real camera: Pocket 4 Pro, Pocket 4, Pocket 3, Action 6, Action 5 Pro, Action 4 and Nano. Offload itself has only been run on the Pocket 4 Pro; the other six are on the Osmosis project's "verified on hardware" list.
- Osmo Action 3, Action 2 and the first Osmo Action are gone from Settings. When one shows up in the scan it's named and marked "not supported" instead of getting a Connect button: nobody has copied from an Action 2 or 3 with this method, and the first Action uses a different one.
- GoPro "coming soon" now matches GoPro's own Open GoPro list: HERO11 Black Mini, MAX 2, MISSION 1 Pro, MISSION 1 and LIT HERO join HERO9 to HERO13 Black. The GoPro driver is still off until it has copied from a real GoPro.
- docs/PLATFORMS.md splits "tested with Offload" from "verified by Osmosis", so no body is called tested that wasn't.

### 2026-12-25 — Send clips to FilmCraft (#108)
Milestone: [After launch](https://github.com/internetartsy/offload/milestone/2) · Labels: `feature`
- Settings → Connected apps lists **FilmCraft**, ArtCraft's open-source video editor, after DaVinci Resolve, on Mac, Windows and Linux. Send starts FilmCraft with the save folder's clips, and FilmCraft opens them as a new project, the way Final Cut Pro's Send does. No file is written and the clips stay where they are. When there are too many to hand over at once, the newest are sent and the window says how many were left out. Without FilmCraft, the window says it isn't installed. FilmCraft is still in early development, and this is not yet tried in a real copy of it.

### 2026-12-25 — Send clips to DaVinci Resolve (#107)
Milestone: [After launch](https://github.com/internetartsy/offload/milestone/2) · Labels: `feature`
- Settings → Connected apps: **DaVinci Resolve**'s Send now starts Resolve (free or Studio, on Mac, Windows and Linux) and shows the clips' FCPXML file, ready for File → Import → Timeline. Resolve has no documented way to open a file it is handed, and its free edition doesn't let another app drive it, so this is one step short of Final Cut Pro's import. Without Resolve, it shows the file as before. Not yet tried in a real copy of Resolve.

### 2026-12-24 — Send clips to Premiere Pro (#106)
Milestone: [After launch](https://github.com/internetartsy/offload/milestone/2) · Labels: `feature`
- Settings → Connected apps lists **Premiere Pro** right after Final Cut Pro, on Mac and Windows. Send writes a Premiere-readable XML of the save folder's clips beside them (never over an older one) and opens it in the newest Premiere installed, as Final Cut Pro's Send does. Without Premiere, it shows the file instead. Not yet tried in a real copy of Premiere Pro.

### 2026-12-22 — Find my drives, and find look-alike photos (#103)
Milestone: [After launch](https://github.com/internetartsy/offload/milestone/2) · Labels: `feature`
- Settings → Second copy has a **Find my drives** button: it lists the drives plugged into the computer with their free space, and one tap makes a drive the second copy.
- Cloud backup has **Find on my network**: it lists WebDAV and SMB servers that answer on the home network (a NAS, Nextcloud). Tapping one opens the add form filled in, so the person only signs in once; the password goes to the system keychain as before. An SMB share is connected in the file manager first, then picked as a folder.
- Settings → Save folder has **Find look-alike photos**, the screen for #100: it lists sets of near-duplicates and shows each in the file manager. It never deletes or moves a photo.

### 2026-12-22 — Label photos with a local image model (#102)
Milestone: [After launch](https://github.com/internetartsy/offload/milestone/2) · Labels: `feature`, `plugin`
- The engine can label the photos in a save folder ("beach", "dog") with tract and an ONNX image classifier the person picks, such as MobileNet. Runs on the computer, goes on no network, downloads no model, and never moves or changes a photo. Off in normal builds: it needs `--features photo-labels`, because tract is large. No screen yet; the window can call `label_photos`.

### 2026-12-22 — Turn a clip's speech into subtitles (#101)
Milestone: [After launch](https://github.com/internetartsy/offload/milestone/2) · Labels: `feature`, `plugin`
- The engine can turn a saved clip's speech into a `.srt` subtitle file beside it, with whisper-rs and a Whisper model file the person picks. Everything runs on the computer: no upload, and Offload downloads no model. It never replaces an existing `.srt` and never touches the clip. Off in normal builds: it needs `--features transcribe` (cmake and a C compiler). No screen yet; the window can call `transcribe_clip`.

### 2026-12-22 — Find near-duplicate photos in a save folder (#100)
Milestone: [After launch](https://github.com/internetartsy/offload/milestone/2) · Labels: `feature`, `plugin`
- The engine can now group look-alike photos (a burst, or one shot copied from two cards) with image_hasher, so the person can pick the keeper. Read only: it never deletes or moves a photo. JPG only; videos need a frame reader Offload doesn't have yet. There is no screen for it yet: the window can call `find_similar_photos`, and the button comes with the Find my drives screen work.

### 2026-12-22 — Claude and other AI agents can read what Offload copied (#99)
Milestone: [After launch](https://github.com/internetartsy/offload/milestone/2) · Labels: `feature`, `plugin`
- A small separate program, `offload-mcp`, answers AI agents over the Model Context Protocol (rmcp, the official Rust SDK). Three tools: list the save folders, total what was copied per camera and folder, and find clips by name, camera or path. Read only: it never opens, moves or deletes a clip, and goes on no network. Not yet bundled with the app; `docs/MCP.md` says how to add it to Claude Desktop or Claude Code.

### 2026-12-22 — A menu bar icon: camera status, Find my camera, Open save folder, Quit (#97)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`
- Offload has a menu bar icon (system tray on Windows and Ubuntu): what the camera is doing, Find my camera, Open save folder and Quit. Closing the window still quits.
- The find-my-camera key now switches to the Transfer screen when Settings is showing.

### 2026-12-22 — Send feedback now has somewhere to go (#94)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`
- **Send feedback** now sends: reports go to offload.live, which emails them. Needs the site route live first.

### 2026-12-22 — CLAUDE.md: what Offload is, commands, status, saving tokens (#98)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `documentation`
- The guide for Claude gains a short description, the main commands, rules on branches, drafts and usage data, ways to save tokens and the current status. No change to the app.

### 2026-12-22 — Faster Wi-Fi: pause AirDrop while copying, if you allow it (#96)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`
- New "Faster Wi-Fi" switch on macOS (off by default): pauses AirDrop and Handoff while copying, after an administrator prompt. Not yet tried with a camera.

### 2026-12-22 — Usage sharing reads its Umami address from the build (#95)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`
- Opt-in usage sharing can now be pointed at an Umami site when the app is built. Still off unless you turn it on.

### 2026-12-22 — A sign-in gate, switched off (#69)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`
- Groundwork for Google and Apple sign-in. Off by default with no in-app switch; sign-in can't complete until the auth Worker is built (`docs/ACCOUNT-LOGIN.md`).

### 2026-12-22 — Newer GitHub Actions: setup-node 7.2.0, action-gh-release 3.0.5 (#68)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `chore`
- Dependabot's version bumps in the build workflow. No change to the app.

### 2026-12-22 — Free month, then 30 clips a month; paid features gated (#67)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`
- The first offload starts a one-month free trial with unlimited clips; after it the free plan copies 30 clips a calendar month. A paid plan copies without limit. "Check each copy" is now a paid feature, in the free month too. Counted on the computer, no prices in the app.

### 2026-12-22 — One working branch: `master` (#92)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `chore`, `documentation`
- The `dev` branch is retired. Work branches from `master` and merges back into it; `main` still holds releases. Dependabot's app updates go to `master`.

### 2026-12-22 — Bring `main` into `master`: Send feedback joins the newer screens (#93)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `chore`
- The Send feedback form from `main` is now what the toolbar, footer, command palette and Settings → About open. The dialog keeps the support file and Copy details; the feedback type buttons are gone. Sending is still switched off until the feedback Worker's address is set.
- Settles the conflicts between `master` and `main`.

### 2026-12-21 — A search box for every action, and confetti on a clean copy (#89)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`, `plugin`
- ⌘K on a Mac, Ctrl+K on Windows and Ubuntu, or Search in the footer, opens one search box for every action (Find my camera, Find a clip, Check for updates, Send feedback, the guide, licences) and every Settings group. It uses bits-ui's Command, already in the app, so no new package.
- When a card is done and every clip copied, a short burst of confetti (canvas-confetti). Never with reduced motion, never for a copy with problems or with nothing new, and loaded only then.
- Left out from the catalogue's group G: barcode-scanner (Offload gets the camera's Wi-Fi details over Bluetooth, and no camera it supports shows them as a QR code), haptics and vaul-svelte (the tablet app can't copy yet: joining the camera's Wi-Fi and Android Bluetooth are still to build, and this workspace can't build the tablet app to test them; vaul-svelte has had no release since March 2025).
- Left out from group H: paneforge (the clip preview opens over the list, not beside it), @tanstack/table-core (Find a clip is a short list of matches, not a table), valibot (the screens only read Offload's own engine, whose answers Rust's types already shape, and there is no settings import), comlink (the file list already draws only the rows on screen and history search runs in the engine), @neodrag/svelte (the order of cloud destinations changes nothing: every file goes to each one).

### 2026-12-21 — Drag a clip out, and a key to find the camera (#88)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`, `plugin`
- A copied clip or photo has a grip at the start of its row: drag it into Finder, Explorer or an editor's media bin to copy it there. Offload checks the file is in a save folder first, and the drag always copies, never moves.
- Settings → General gains Find my camera key: ⌘⇧O on a Mac, Ctrl+Shift+O on Windows and Ubuntu, brings Offload forward and looks for the camera from any app. Off until you turn it on; if another app already uses that key, the switch stays off and says so.
- Left out from the catalogue's group F: positioner (Offload has no menu-bar or tray icon to place a window under yet), cli (a copy without the window is a large change of its own), macos-permissions (Offload already checks Bluetooth itself), window-vibrancy (it needs a see-through window, which changes the whole look), decorum (no release since September 2024).

### 2026-12-21 — Distance and time on the clip map (#87)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`, `plugin`
- The clip map says how far the clip's route went and for how long, such as "2.4 km in 12 min", measured along the ground with @turf/length.
- Left out from the catalogue's group E: pmtiles (offline maps need a large tile download for each region, which Offload would have to host), tauri-plugin-geolocation (it works on phones and tablets, not on the desktop app), suncalc (its package lists no licence, so the licence check would refuse it).

### 2026-12-21 — Clip sound as a waveform, and a photo viewer (#86)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`, `plugin`
- The clip preview shows the clip's sound as a waveform under the video; click or drag on it to jump. The engine reads the audio (symphonia), so the window never decodes the whole 4K file. A clip with no readable sound shows no waveform.
- Copied JPEG and PNG photos get a View button: a full-screen viewer (PhotoSwipe) that swipes between every photo in the list, with zoom. DNG and HEIC still open in your photo app.
- Left out from the catalogue's group D: openh264 thumbnails (H.264 only; most 4K clips are H.265), embla-carousel (no tablet layout yet, and the photo viewer already swipes), kamadak-exif (nom-exif already reads EXIF).

### 2026-12-21 — Cloud backup to an SFTP server, and a tested Google sign-in (#85)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`, `plugin`
- Cloud backup gains SFTP (SSH): back up to a NAS or server with your SSH key. macOS and Linux only; the server must already be known to your computer (connect once with `ssh` in Terminal), so a look-alike server is refused.
- The Google Drive sign-in now uses the `oauth2` library for the safety checks (PKCE, the state check, swapping the code for a token) instead of hand-written code. Nothing changes on screen.
- Left out from the catalogue's group C: FTP (sends passwords and footage unencrypted), Dropbox and OneDrive (each needs an app registration only the owner can create), Cloudflare R2 (already works through S3), age encryption (encrypted files change size, which breaks the resume and size checks, and restoring needs the age tool).

### 2026-12-21 — Find a clip: a searchable copy history (#84)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`, `plugin`
- Settings → Storage gains Find a clip: search every clip Offload has copied by file name, camera or folder, including clips on a drive that isn't plugged in (marked so), and see when the same clip was saved more than once.
- The index is one redb file (`history.redb`) in the app's data folder, rebuilt from each save folder's record; the record in the folder stays the source.
- The FCPXML export walks folders with walkdir.
- Left out from the catalogue's group B: rusqlite (redb does the same job in pure Rust), jiff (overlaps the `time` crate already in), tauri-plugin-store (overlaps the settings file).

### 2026-12-21 — Settings redesign (#83)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`
- Settings has eight groups: General, Notifications, Where copies go, Cloud backup, Connected apps, Billing, Storage, About.
- General: your name, open at login, and "Help us improve" with a Share usage data switch, off until turned on (three events, app version and kind of computer; never clips, file names, cameras or names).
- Notifications: one switch for the "copy finished" notification.
- Where copies go: Save folder, Second copy and Copy by the folders as three tabs in one card, then Check each copy.
- Connected apps: Final Cut Pro and DaVinci Resolve get an FCPXML of the save folder's clips; CapCut and Edits open the folder.
- Billing: the plan (free month, clips left, paid until), the licence key (moved here from Cloud backup) and Supported cameras. No prices.
- Usage data sends nothing yet: the Umami host and site id are empty until set up.

### 2026-12-21 — Repo rules, CHANGELOG and a shorter README (#82)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `chore`, `documentation`
- `CLAUDE.md` gains the working rules: one stacked PR per change into `dev`, nothing merged without the owner's word, checks run locally, no prices shown before launch, a CHANGELOG entry and labels on every PR.
- `README.md` keeps what Offload is, how it's built and what it does; build, signing and install steps moved to `docs/DEVELOPMENT.md`.
- This file starts, with labels and milestones on GitHub.

### 2026-12-21 — Faster transfers: big clips in parallel pieces (#81)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `performance`, `camera`
- A fresh clip of 64 MB or more is fetched as 3 byte ranges at once when the camera answers ranges; anything else falls back to one stream. Copy checks and resume are unchanged.
- Pausing AWDL on macOS was left out: it needs administrator rights.
- Not measured on a real camera yet.

### 2026-12-21 — Go back to the previous Wi-Fi (#80)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `bug`, `camera`
- After a copy, and when Offload quits, the computer rejoins the Wi-Fi it was on before joining the camera, on macOS, Windows and Ubuntu.

### 2026-12-21 — Tests and checks (#79)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `tests`, `plugin`
- thiserror, bytesize and humantime in the engine; nextest, coverage and mutation-test configs; Dependabot into `dev`; cargo-auditable release builds.

### 2026-12-21 — Copy and camera link (#78)
Milestone: [Launch](https://github.com/internetartsy/offload/milestone/1) · Labels: `feature`, `plugin`, `camera`
- Ten libraries: backoff retries, a bigger camera receive buffer, shoot-time on saved clips, instant second copies where the drive allows, parallel copy checks, an optional upload speed cap, adapter details in the log, a network-drive finder, a low-battery warning and a drive list.
