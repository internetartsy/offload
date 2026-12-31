# Decisions

Append-only. The things a new session would otherwise re-derive, get wrong, or
undo. Newest first. One entry per decision, with the date and *why* — the why
is the part that stops it being reversed by accident.

Read this at the start of a session that touches the app. Add an entry when a
decision is made that outlives the task: a trap found, a fix rejected, a
convention settled. Do not record what the code already says plainly, and do
not record task progress — that is what PRs are for.

## 2026-12-31

- **The website's Postgres is the record of licences; the app checks a key
  there first.** `license::activate` asks `https://offload.live/api/licence`
  (offload-site, `src/lib/server/licences.js`) to turn the key on for this
  computer and keeps the v2 token it hands back. Only when the site can't
  answer for the key (no connection, `unknown_key`, not set up, a server
  error) does it ask the checkout Worker as before, so keys sold before the
  Worker writes to Postgres still work. Postgres over the Worker's Cloudflare
  KV because the owner asked for server-held licences on Postgres, the Worker
  isn't deployed so nothing has to be moved, and KV can't count seats
  reliably (it is eventually consistent).
- **A v2 token is good only on its own computer and until its `recheck_by`.**
  The site writes `recheck_by` as issued + `product_rules.offline_grace_days`
  (14, a placeholder), never past the plan's end. Past it the paid features
  wait (`CheckNeeded`) until the daily check reaches the site; the plan
  itself isn't touched. The token's `device` is SHA-256 of the operating
  system's machine id (IOPlatformUUID, MachineGuid, /etc/machine-id, or the
  install id where none), so the id itself never leaves the computer and a
  copied `license.json` reads as `OtherComputer`. `plan_allows` still turns
  the result into yes or no, unchanged.
- **Only a refund or a stop from the site withdraws a licence.** An ended
  plan, a seat freed elsewhere, an unknown key or server trouble leaves the
  saved token, which runs out by itself. A server problem can never switch
  off everyone's paid features at once (the same rule as the Worker check).
- **"Turn off on this computer" frees the seat at the site before forgetting
  the token**, so it needs the internet; offline it says so and changes
  nothing. The site is told the install id, the device hash, the OS, its
  version and the app version, never the computer's name.

## 2026-12-22

- **Photo labels are an opt-in build feature with a model the person picks.**
  tract-onnx adds about 160 crates, so it sits behind `photo-labels` in core
  and the app. tract is pinned to 0.22: 0.23 needs Rust 1.91. The tests use a
  282-byte model in `fixtures/onnx/` (the average of each colour channel), made
  with the onnx Python package, so they need no download. It labels JPGs only
  and reads nothing but the save folder the window names.

- **Speech to text is an opt-in build feature with a model the person picks.**
  whisper-rs builds whisper.cpp with cmake at compile time, which every
  contributor and CI runner would otherwise need, so it sits behind the
  `transcribe` feature in core and the app. Offload never downloads a model:
  the person picks a ggml `.bin` file, so nothing goes on the network and the
  app stays small. Output is a new `.srt` beside the clip, never a replacement.
  fastembed (search by meaning) was left out for now: its ONNX Runtime is
  fetched from pyke's CDN at build time and its models from Hugging Face.

- **Similar photos never delete anything.** `camera/similar.rs` only groups
  JPGs whose gradient hashes differ by 6 bits or fewer (of 64); picking what to
  keep is the person's, because footage is their data. image_hasher is pinned
  to 3.1: 4.x needs Rust 1.96. The window may only ask about a save folder.

- **The MCP server is its own read-only program and reads the ledgers, not
  `history.redb`.** redb allows one open handle per file and the running app
  holds the index, so a second process would fail or block. The ledgers are the
  record anyway. No write tools on purpose: an agent never deletes or moves
  footage. It lives in `src-tauri/mcp/`, a workspace member, so the app binary
  carries none of rmcp.

## 2026-12-21

- **The command palette's actions are plain data in `$lib/commands.js`.**
  The palette (bits-ui Command, lazy-loaded on ⌘K / Ctrl+K) only lists and
  filters; App.svelte's `runCommand` does the work, so a new action is one
  line in the list and one branch there. "Find my camera" reaches
  CameraPicker as a window event (`offload:find-camera`), the same path as
  the global key's engine event, and is left out while a copy runs.

- **Confetti runs without a worker.** canvas-confetti's default uses a
  blob: Web Worker, which the window's CSP doesn't allow and shouldn't, so
  `celebrate` makes its own instance with `useWorker: false`. It fires only
  on a clean finish with something copied, never with reduced motion.

- **No tablet-only plugins until the tablet app can copy.** Group G
  (barcode-scanner, haptics, vaul-svelte) waits: the tablet build still
  lacks joining the camera's Wi-Fi and Android Bluetooth start-up, and the
  cloud workspace has no Android or iOS tools to build it. Revisit when the
  tablet app copies a real card.

- **Dragging a file out goes through our own `drag_out` command, copy only.**
  It uses the `drag` crate (the one behind tauri-plugin-drag) rather than the
  plugin, so the window can't start a drag of any path: the engine first
  checks the file is a clip or photo in a save folder (`saved::saved_media`).
  The mode is always Copy, so dropping into Finder never moves footage out
  of the save folder. `drag` is pinned `~2.1.1` because 2.2 needs Tauri 2.13
  and the app is on `~2.12`. Untested on a real Mac or Windows drag here.

- **The find-my-camera key is opt-in and saved only once it is registered.**
  `CommandOrControl+Shift+O`, off by default. `set_find_shortcut` registers
  or drops the key first and writes the setting only if that worked; at
  launch, a key another app has taken since turns the setting back off
  rather than failing quietly. The plugin is used from Rust only, so the
  window has no global-shortcut permission and can't register keys itself.

- **The waveform is the engine's, not the window's.** `camera::waveform`
  decodes the clip's audio with symphonia (AAC and PCM in MP4/MOV only, to
  keep the build small), keeps a peak per 10 ms and folds them into 600 bars
  scaled to the loudest. wavesurfer.js only draws those peaks and follows the
  `<video>`; it never fetches or decodes the file, which on a 4K clip would
  load gigabytes into the window. A clip it can't read gets no waveform, not
  an error. The fixture `fixtures/audio/quiet-then-tone.mp4` is one silent
  second then a 440 Hz tone, made with ffmpeg; the tests don't need ffmpeg.

- **The photo viewer opens only JPEG and PNG from a save folder.**
  `saved::saved_photo` checks each path the same way as a clip for the
  preview, then `allow_photos` adds it to the asset scope (which starts
  empty); the window's `img-src` now allows the asset protocol for this.
  DNG and HEIC are left to the person's photo app because not every webview
  can show them. PhotoSwipe needs each photo's size, so the viewer opens with
  a placeholder size and corrects each one as it loads.

- **SFTP backup is key-only, strict about the server, and macOS/Linux only.**
  `Kind::Sftp` stores no password (`needs_secret` false): opendal's SFTP drives
  the system `ssh`, so it signs in with the person's key or agent, and
  `known_hosts_strategy("strict")` refuses a server that isn't already in
  `known_hosts`, so a look-alike on the network can't take footage. That same
  `ssh` dependency is why it is cfg'd to macOS and Linux; on Windows the
  destination says so instead of failing oddly, and the form hides it.
  FTP was rejected: it sends the password and the footage in the clear.
  age encryption was rejected for now: an encrypted file's size differs from
  the clip's, which breaks the resume-from-what-was-kept and size checks.

- **Google sign-in uses the `oauth2` crate with its HTTP clients off.** It
  makes the PKCE pair, the state, the consent address and the code swap; the
  request goes through `send()` over our reqwest blocking client, so no second
  HTTP stack. The secret goes in the form body (`AuthType::RequestBody`), as
  Google's installed-app flow expects. Token renewal and the redirect server
  stay ours. The error words are the same as before, and `tests/gdrive.rs`
  checks the swap, a cancelled sign-in and a forged state.

- **The copy index is a cache of the ledgers, in redb.** `camera::index`
  keeps one row per ledger entry in `history.redb` in the data folder, so a
  search still finds clips on a drive that isn't plugged in. Each search
  refreshes first: a reachable folder's rows are replaced by its ledger, an
  unreachable or unreadable one keeps its last rows. The ledger in each save
  folder stays the record; deleting `history.redb` loses nothing that the next
  search with the drives plugged in can't rebuild. redb over rusqlite: pure
  Rust, no C build, and the data is a plain key-value list. It is opened once
  per run (`OnceLock` in `lib.rs`) because redb allows one handle per file.
  The "copies" count (same file name and size in more than one place) is only
  shown; the transfer does not yet skip a clip saved from another card, since
  a name and size match is not proof of the same clip.

- **Settings in eight groups; usage data opt-in; FCPXML for editors.** The
  order is General, Notifications, Where copies go, Cloud backup, Connected
  apps, Billing, Storage, About, as the owner set it. Usage data goes to Umami
  and is off by default (`share_usage` false); only the three events in
  `usage.js` are sent, with the app version and OS, never paths, clip names,
  camera names or the person's name, and nothing is sent unless the build had
  `VITE_UMAMI_HOST` and `VITE_UMAMI_SITE` (and the CSP allows the host). Final Cut Pro and
  DaVinci Resolve take FCPXML 1.10 (one file, written beside the clips with
  `create_new`, so an older export is never replaced); CapCut and Edits have
  no import format Offload can write, so they get the folder. Premiere Pro
  doesn't read FCPXML, so it gets a Final Cut Pro 7 XML (`xmeml`, `.xml`)
  through the same never-overwrite writer, counted at a 30 fps timebase
  because the clip reader gives no frame rate; Premiere reads the real rate
  from each file. Send opens it in the newest `Adobe Premiere Pro <year>`
  folder (`/Applications`, `Program Files\Adobe`), found by folder name
  because the year is in both the name and the bundle id; a beta only when no
  release is installed. With none found, the window shows the file instead. DaVinci
  Resolve's Send starts Resolve (`open -a` by name on a Mac, the installer's
  `Resolve.exe` or `/opt/resolve/bin/resolve` elsewhere) and shows the file
  for File → Import → Timeline: Resolve has no documented way to open a
  file it is handed, its
  scripting API refuses outside apps on the free edition (and 21.1 took
  scripting out of free altogether), and on Studio it also needs Python and a
  preference turned on, so a one-click import was rejected as unreliable.
  FilmCraft (ArtCraft's open-source editor) takes media files on its command
  line (`filmcraft -- clip…`) and opens them as a new project, so its Send
  starts it with the clips and writes no file: the newest clips that fit a
  30,000-character command line (Windows' limit is 32,767), from the
  installer's path on each system. Its control server was not used, because it
  can't reach a window that is already open. The licence key
  moved from Cloud backup to Billing so it lives in one place. Billing shows no
  price until just before launch (root CLAUDE.md working rule 4). When #67
  (plan gating) lands, Billing reads its `plan_state` for the free month and
  clips left; until then it shows the licence alone.

- **Big files in pieces, and no AWDL pause.** A fresh file of 64 MB or more
  is fetched as 3 byte ranges at once, sized from the camera's HEAD answer
  (not the listing), and only while the camera answers each range with 206 and
  exactly that length. The first piece writes straight into `.part` from byte
  0 and the others into `.part.1`, `.part.2`, appended in order at the end, so
  `.part` is always a clean start of the clip and the one-stream path resumes
  it unchanged. A cut or failed piece carries on as one stream for that file; a
  camera that ignores ranges gets one stream for the rest of the job. With copy
  checks on, each piece is hashed as it arrives and compared with the same
  bytes read back, and the whole-file digests come from that read-back. A
  resumed file always goes as one stream. Not measured on a camera yet: three
  connections may be no faster over one Wi-Fi radio, so `Parallel::OFF` turns
  it off.
- **Pausing AWDL is opt-in** ("Faster Wi-Fi", macOS, off by default).
  `ifconfig awdl0 down` needs administrator rights and macOS turns AWDL back
  on by itself, so one admin prompt per copy starts a root loop that keeps it
  down and restores it when the job's flag file or Offload's process goes
  (`camera/awdl.rs`). No privileged helper is installed. Not measured on a
  camera: it may make no difference.

- **Back on the person's own Wi-Fi after a copy.** Before the first camera
  join the engine notes the network the computer is on (macOS network name,
  Linux nmcli connection, Windows netsh profile) and rejoins it with the saved
  password when a job ends for any reason and when the app quits. The first
  note stands until it is used, so a second camera in a row never replaces the
  person's network with a camera's. It rejoins only while the computer is still
  on the camera's network or on none: a network the person picked since is left
  alone. Recent macOS hides the network name from apps without Location access;
  then nothing is noted, the log says so, and macOS's own auto-join decides.

- **Tests and CI (groups I and J of the open-source catalogue).** Engine
  error types derive their messages with thiserror; the words are unchanged
  because the screens and the logs show them. The timing log reads sizes as
  SI units and times with humantime. Dependabot proposes cargo and npm updates
  monthly into master, one PR per ecosystem, after a 7-day cooldown. cargo-nextest,
  cargo-llvm-cov and cargo-mutants are local commands only (`npm run test:rust`,
  `coverage:rust`, `mutants`): Actions jobs don't start while billing blocks
  them, and a full mutants run takes hours (about 1150 mutants with the config,
  20 to 40 s each). cargo-auditable runs only on the macOS and Linux release
  builds because Tauri's runner flag needs a shell script that Windows can't
  run. Left out on purpose: Playwright with tauri-driver (no WebDriver on
  macOS), Prettier (the first run reformats most files and clashes with open
  PRs #67 and #69) and lefthook (it installs a git hook on every developer's
  computer at npm install).

- **Copying and the camera link (group A of the open-source catalogue).**
  Dropped-file retries wait 1, 2, 4, 8, 8, 8 s (backon). The camera socket
  asks for a 4 MB receive buffer and carries on if the system gives less
  (socket2). Saved files and second copies get the camera's shoot time as
  their modified time, from the media list or the DJI file name read as local
  time (filetime, chrono); the cloud ledger keys on size and modified time, so
  that time must not change after the rename. Second copies use a
  copy-on-write clone where the drive can (reflink-copy) and, with copy checks
  on, are read back in parallel; a mismatch is logged and marked, never
  deleted (rayon). starship-battery and sysinfo are desktop-only targets
  because neither builds for iPadOS or Android; sysinfo stays on 0.38 while
  the Rust floor is 1.90 (0.39 needs 1.95). The network finder, drive list,
  battery and adapter line have engine commands but no screen yet.

- **Workflows: checkouts don't keep the token, and caches are off on release
  tags** (zizmor). `persist-credentials: false` on every checkout, no npm
  cache in setup-node, and every cache step has `if: !startsWith(github.ref,
  'refs/tags/')`, so a cache filled by a PR can never reach a published
  installer. zizmor can't read that `if`, hence the ignore comments.
- **The screens have size limits** (`desktop/.size-limit.json`): first
  screen 185 kB, styles 31 kB, all code 655 kB, brotli, set about 10% above
  their size on this date. Raising a limit is fine when a change is worth
  it; say why in the PR.
- **Screens never import the engine, scripts or test files, and have no
  import cycles** (dependency-cruiser, `npm run deps`). The shadcn `dialog`
  and `scroll-area` parts imported their own `index.js`; they now import the
  sibling file directly. Keep it that way when regenerating shadcn parts.
- **cargo-deny checks licences and crate sources; cargo-audit keeps the
  advisories.** `deny.toml` repeats `about.toml`'s licence list, so change
  both together. CI runs `cargo deny check licenses bans sources` only: a
  second advisories list would drift from `.cargo/audit.toml`. The app crate
  is `publish = false` so its path dependency on the engine is allowed.
- **Release notes are shown through `releaseNotes` only** (marked, then
  DOMPurify with a short tag list and no attributes). Links and pictures are
  dropped on purpose: a note must never send someone to a page or load
  anything. Never `{@html}` an update's `body` without it.
- **Every npm package bundled into the screens needs a licence the build
  accepts** (`OPEN_LICENCES` in `vite.config.js`); an unknown one stops
  `npm run build`. The Rust list is `desktop/public/licenses/rust.txt`, made
  by `npm run licenses` (cargo-about). Re-run it after changing Cargo.toml;
  `about.toml` holds the accepted licences and a clarify for nom-exif, which
  has no licence field.
- **Component tests are `*.spec.js` (Vitest, jsdom); layout tests stay
  `*.test.js` (`node --test`).** The two runners must not pick up each
  other's files.
- **The first-run guide (driver.js) shows once per computer**
  (`offload.guide.v1` in localStorage) and only on the start screen, never
  over a running copy. Settings > About shows it again.
- **The window can only load clips Rust has checked.** The asset protocol
  is on with an empty scope; `allow_preview` adds one file at a time, and only
  a finished video (`camera::saved::saved_clip`) inside a save folder. Do not
  give the scope a folder or a glob.
- **The clip map is the one screen that reaches the internet on its own.**
  Tiles and fonts come from OpenFreeMap (`tiles.openfreemap.org`, no key) and
  only once the map is opened. The route is drawn from the clip locally and is
  never sent. A new tile host needs a matching `connect-src` entry in the CSP.
- **A .gpx is only ever a new file** (`create_new`). If one with that name is
  there, nothing is written; never switch it to overwrite.
- **The folder watcher only listens for removes and renames.** Offload's own
  copies create files, and the window already hears about those.
- **`tauri-plugin-os` and `tauri-plugin-prevent-default` are used from Rust
  only**, so there is no npm package to keep in step with the crate. Keep
  Shift+Tab (keyboard users) and Ctrl+F (file search) out of the blocked
  shortcuts. `prevent-default` is pinned to 6.0.1 and `notify` to 8.2 because
  newer releases need a newer Rust than the 1.90 floor.

## 2026-12-20

- **Cloud destinations take plain http:// only on this network.** WebDAV
  sends its password with every request, so http:// to a server on the
  internet would put the password and the footage on the wire unencrypted.
  `endpoint_ok` in `cloud/config.rs` allows http:// for localhost, `.local`,
  `.lan`, `.home.arpa`, `.internal`, dotless names and private/link-local
  addresses, and `open_opendal` re-checks, so a destination saved by an older
  version is refused too. An address with `user:password@` is refused: the
  destinations file is plain JSON and the password belongs in the keychain.
  Don't loosen this to "any http://" for a NAS reached by a public name; that
  NAS can use https://.

## 2026-12-21

- **The free plan starts with a one-month free trial with unlimited clips;
  after it, an unpaid install copies `usage::FREE_CLIPS_PER_MONTH` (**30**)
  clips a calendar month.** Paid stays unlimited. This replaces "30 a month from
  day one" in the 2026-12-09 entry below; the paid feature set is unchanged
  (Check each copy, card cleanup and cloud backup stay paid during the trial).
  The trial lasts `usage::TRIAL_DAYS` (30) days from the **first offload**, not
  from install, so someone who installs and connects a camera weeks later still
  gets the whole month. Clips copied during the trial don't count toward the
  month's 30. The decision is one function, `FreeCap::for_offload`, so the
  engine still only sees "a cap or no cap" and the trial is tested end to end
  in `core/tests/plan_gating.rs`.
- **Trial, monthly limit and auto-lock all work with no internet.** The trial
  start and the monthly count live in `<data>/usage.json`; the paid licence is
  the existing offline Ed25519 token, which stops unlocking by itself at its end
  date, putting the install back on the free plan (the trial already used, so
  30 a month). *Clock guard:* `usage.json` also keeps the latest time the
  install has recorded, and the free-plan checks use whichever is later, that
  or the clock, so setting the clock back gives back neither trial days nor
  clips. *Trade-offs, accepted for an offline design:* deleting the data folder
  (or `usage.json`) starts a new trial; a clock set wrongly far ahead ends the
  trial early and sticks; and the paid licence's end-date check still reads the
  raw clock, so setting the clock back keeps an expired licence working offline
  (the guard is deliberately not applied there, so a wrong future clock can
  never lock out someone who paid).

## 2026-12-09

- **What a paid plan buys changed: the free plan now has a monthly copy cap,
  and "Check each copy" became paid.** Free: copy up to
  `usage::FREE_CLIPS_PER_MONTH` (**30**) clips a calendar month, sorted, with
  pause and resume. Paid: unlimited copying, Check each copy (verify), card
  cleanup, and cloud backup. *Why 30, and why these four:* the free tier has to
  be useful enough that a casual user offloading a small shoot never pays, yet
  tight enough that a working creator — whose cards hold dozens of clips per
  session — meets it within a shoot or two. 30 is one comfortable small shoot a
  month. The paid set is exactly the four features that cost the user nothing to
  gate and clearly add value: the three that already existed (verify, cleanup,
  cloud) plus removing the cap. Sorting and pause/resume stay free because they
  are table stakes, not a reason to pay. Change the number in one place
  (`usage::FREE_CLIPS_PER_MONTH`); the UI reads it, never hard-codes it.
- **The monthly count lives in `<data>/usage.json`, by UTC calendar month —
  never in the save folder's copy ledger.** The ledger
  (`.osmorelay-copied.json`) answers "does this destination already hold this
  file?" so a copy is never fetched twice; it is per-destination, lives in the
  footage folder, and the person may move or delete it. The cap needs a count
  that is per-install, survives a changed save folder, and is nobody's footage.
  So `usage.rs` keeps its own tiny file. The reset is lazy: a stored count from
  an earlier month reads as zero, so there is no scheduler to run. The month is
  UTC, not local, so the boundary is identical on every machine and the reset
  test is deterministic; a few hours' skew at month-end on a free counter is not
  worth a time-zone dependency (the crate deliberately has no `chrono`).
- **The cap stops the job *between* files, never mid-copy.** The free check runs
  at the top of the transfer loop (`job/transfer.rs`): if the month is at the
  cap and files are still queued, the rest are marked stopped (with why) and the
  job ends with the limit flagged in the snapshot. A file already downloading is
  never interrupted — a half-written `.part` must never be left looking like a
  cap decision. Each finished fetch bumps the count once; skips and resumes do
  not (they are not freshly copied bytes). The paid/dev gate is applied once, in
  `start` (`lib.rs`), by setting `env.free_cap`; the engine itself only sees a
  cap or no cap, which keeps it testable with temp folders (CLAUDE.md rule 2).
- **`license::plan_allows(&result, Feature)` is the one place that reads the
  license result into a yes/no, and it does not touch the Ed25519 check.** The
  offline signature + end-date verification in `license::verify`/`current` is
  unchanged; `plan_allows` only maps its `Ok`/`Err` onto the four `Feature`s,
  all of which unlock together with any running licence. `license::allows(dir,
  f)` adds the development-build override (debug builds unlock everything, like
  `cloud::plan`), so the free-plan UI and cap are invisible in a dev or locally
  licensed build and are exercised by tests, not by eye. Keep new paid features
  going through `Feature` + `plan_allows`; don't scatter `license.is_ok()`.
- **The login gate is off by default (`require_login`, hand-set), and stays off
  until the auth Worker exists.** A session can only be issued by the Worker
  (`api/auth` in offload-site, not built yet), so a default-on gate would lock
  everyone out of a build where sign-in cannot complete. Turn it on by hand in
  settings.json, exactly like `experimental_gopro`. Don't make it default-on,
  and don't add an in-app switch, until Google sign-in is live end to end.
- **The session token reuses the licence scheme, not a new one.** Same Ed25519
  key as the checkout Worker (`license::PUBLIC_KEY`), same
  `base64url(payload).base64url(sig)` shape, verified offline (`account.rs`).
  One Worker key signs both licences and sessions; they never collide because
  each is checked on its own route. The 30-day offline grace *is* the token's
  own `expires_at`, so an offload in the field needs no connection. Don't invent
  a second key or a server round-trip to keep someone signed in.
- **Account login's backend is specced here, built in offload-site.** The whole
  `/auth/google` + `/auth/apple` contract is in `docs/ACCOUNT-LOGIN.md`; the app
  only *verifies* a Worker-signed session. Don't add an auth server to this
  repo — the Worker half belongs with the checkout Worker in offload-site.
- **Apple sign-in is a deliberate "coming soon" stub, blocked on setup, not
  code.** It needs an Apple Developer account, a Services ID, an HTTPS return
  URL (Apple forbids a loopback/localhost redirect — unlike Google), and the
  signing entitlement the self-signed local build can't carry. Don't try to
  wire it against localhost; it can't work.
- **Debug builds sign in a local "dev" account so the gate is usable before the
  Worker.** `account_sign_in_google` in a debug build writes a `{"dev": …}`
  marker to `session.json`; a release build reports sign-in isn't set up. The
  dev path is `#[cfg(debug_assertions)]` only — never reachable in a release
  build, which requires a real Worker-signed token. Don't widen it.

## 2026-12-07

- **Settings is a curated camera list, not the entire engine catalogue.**
  It shows the nine requested DJI Osmo bodies and five GoPros (coming soon).
  Filter the engine's entries for presentation; do not remove detection or
  unsupported-camera explanations just to hide a model from Settings.

## 2026-11-07

- **`test = true` under `[lib]` does nothing. Don't add it back.** It was once
  added on the belief that `cargo test` skipped the `src/` unit tests. It does
  not: `crate-type` lists `rlib`, which keeps the test harness. Verified —
  `cargo test --lib` runs the full set without it.
- **A Tauri plugin's Rust crate and its npm package must match on
  major/minor.** `tauri build` refuses to start otherwise, and neither
  `cargo test` nor `cargo audit` catches it. Bumping `tauri-plugin-*` in
  `Cargo.toml` means bumping `@tauri-apps/plugin-*` in `desktop/package.json`
  in the same commit. This broke a green Ubuntu build once.
- **`zip` is pinned through `tauri-plugin-updater`.** The 7.5-high
  RUSTSEC-2026-0429 needed `zip >= 9`, which only arrived with updater
  `2.14.1`; the lockfile alone could not move it. If an advisory names a crate
  we do not depend on directly, look for the plugin that pins it.
- **`Path::join` does not rewrite separators inside the string it is given.**
  `root.join("a/b/c")` yields mixed separators on Windows. Build paths
  component by component, especially in tests that compare paths as strings.
- **A just-closed loopback port does not reliably report
  `ConnectionRefused`** — Windows may time out instead. Test the error-kind
  decision directly (`refusal_means_present`), not through a socket. And do
  not widen the rule to accept `TimedOut`: a timeout is what an absent camera
  looks like.
- **`macos-14` cancelling in ~1s with no logs is an account runner limit**,
  not a code failure. It reproduces identically on unrelated diffs with
  `fail-fast: false` and no `concurrency` block. Don't chase it in the repo.
- **The product site is `internetartsy/offload-site`.** `website/` was deleted
  from this repo on this date. Before deleting it, three changes that existed
  only here were ported over (the per-model download email, the model-name
  sanitiser, Osmo Action 2/3 in the camera list). **The Vercel project still
  points at this repo and must be repointed** at offload-site with root `/`.
- **`--card` means different things in the two repos, on purpose.** `#f4f5f6`
  here (a card on a white window), `#ffffff` on the site (a card on warm
  paper). Do not "sync" them. See `desktop/DESIGN.md`.
- **Appearance follows the clock and is not a setting** (`daynight.js`). There
  is no stored preference to honour; adding one is a product decision, not a
  tidy-up.

## 2026-10-13

- **Paired but no Wi-Fi details after 45s is a failure, not a hang**
  (`NO_WIFI_DETAILS_AFTER`). The AP switch is written
  `WithoutResponse`, so a dropped frame is silent; the session reports the
  last mode it read instead of spinning on telemetry.
