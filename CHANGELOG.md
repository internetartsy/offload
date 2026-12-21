# Changelog

Every pull request adds one dated entry here, newest first, in the same PR.
An entry says what changed for the person using Offload (or for whoever works
on the repo), the PR number, and the milestone it belongs to. Dates are
`YYYY-MM-DD`, the day the PR was opened. When a PR changes before it merges,
update its entry rather than adding a second one.

Milestones: [Launch](https://github.com/internetartsy/offload/milestone/1) ·
[After launch](https://github.com/internetartsy/offload/milestone/2)

## Unreleased

### 2026-12-21 — Settings redesign (PR number below)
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
