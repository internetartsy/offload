# Offload — guide for Claude

Offload 2.0 is the Tauri app in `desktop/` (Rust engine + Svelte screens).
The Python desktop app it replaced is kept as the tag `v1.1.1-python`; don't revive it
on `main`. Work inside one folder at a time; read that folder's `CLAUDE.md`.
The product site used to be `website/` here and now lives in its own repo,
`internetartsy/offload-site`.

| Folder | Read |
| --- | --- |
| `desktop/` — Offload (Tauri 2, Rust, Svelte 5) | `desktop/CLAUDE.md`, skill `offload-desktop` |
| the product site | its own repo, [`offload-site`](https://github.com/internetartsy/offload-site) |

Which cameras work and which platforms they work on: [`docs/PLATFORMS.md`](docs/PLATFORMS.md).

## Rules

1. **Never import across folders.** Each builds and ships on its own.
2. **Tests must not touch the person's machine.** Rust tests use temp
   folders, the demo camera and a fake command runner for Wi-Fi; never a real
   folder picker, Bluetooth radio or network join.
3. **Footage is the person's data.** Never delete or overwrite files in a save
   folder (`~/Movies/Offload` or one they chose). Copies never overwrite: a
   name clash gets `-1`, `-2` …
4. **Don't close the running app** to rebuild; ask the person to quit it.
5. **Never delete any copy of Offload.app** (Trash, `rm -rf`, a backup
   copy): AppCleaner's SmartDelete sees bundle id `app.offload.desktop` go
   and empties `~/Library/Application Support/app.offload.desktop` (settings,
   pairing identity, licence, logs). Replace the installed app in place
   (`rsync -a --delete` into its contents) and keep backups as zips
   (`ditto -c -k --keepParent`), never as a second `.app`, and never in
   `~/Library/Caches`: clean-up tools empty it along with the app's data.
   `desktop/scripts/update-local.sh` (`npm run update:local`) does all of this.
6. **Captured camera data lives once**, in `desktop/src-tauri/fixtures/osmosis/`.

## Memory between sessions

[`DECISIONS.md`](DECISIONS.md) holds the decisions that outlive a task: traps
found, fixes rejected, conventions settled, and why. **Read it before changing
the app**, and append to it when you settle something a later session would
otherwise get wrong. It is in git and reviewed like code, so it survives
whatever any tooling does or doesn't remember.

It is not a progress log and not a changelog. If the code says it plainly, it
does not belong there.

## Commits

Four levels of branch:

| Branch | Holds | Merges into |
| --- | --- | --- |
| `main` | Released code: what's tagged and shipped | (release tags are cut from here) |
| `master` | Work that's been reviewed, tested together before a release | `main`, by a PR, once the combined build has copied from a real camera |
| `dev` | Work in progress, gathered so it can be tried together | `master`, by a PR |
| `feat/…`, `fix/…`, `ui/…`, `docs/…` | One piece of work | `dev`, by a PR |

Branch new work off `dev`, open its PR against `dev`. A branch that builds on
another open one may target that branch (a stack) until the lower one lands.
An urgent fix for a release goes `fix/…` → `main`, then `main` is merged back
into `master` and `master` into `dev`. End commit messages with the attribution line the session asks for.

## Working rules

1. **One PR per change, into `dev`.** When changes queue up, each branch
   stacks on the one before it, so each PR shows only its own change.
2. **Nobody merges without the owner's word**, given for that PR. That holds
   for `dev`, `master` and `main`.
3. **GitHub Actions jobs don't start on this account (billing)**, so run the
   checks locally before every push and list them in the PR: from `desktop/`,
   `npm run check`, `lint`, `deps`, `knip`, `test:ui`, `test:components`,
   `build`, `size`, `machete`, `deny`; from the root, `typos` and
   `zizmor --offline .`; and `cargo test --workspace` in `desktop/src-tauri`.
4. **No price anywhere** (app, site, docs a customer sees, screenshots) until
   the owner reveals it just before launch. Plan names and what a plan
   includes are fine.
5. **Every PR adds a dated entry to [`CHANGELOG.md`](CHANGELOG.md)**, linked
   to its milestone (`Launch` or `After launch`), and gets labels:
   `feature`, `bug`, `plugin`, `performance`, `camera`, `tests`, `chore`,
   `documentation`, `dependencies`.

