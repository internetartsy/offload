# Memory — remembering how this person works

**Status: design, not built.** Nothing in `desktop/` implements this yet.

A new feature for the desktop app. Offload already remembers *what it copied*;
it remembers nothing about *how this person works*, so every session starts
from the same defaults however many times they have corrected them.

## What it is, and what it is not

**It is** a local, deterministic preference memory: Offload notices what the
person actually chose last time for this camera, and offers that next time
with a visible reason and one tap to accept.

**It is not** a language model, and nothing about it talks to a network. The
word "agent" here means "it acts on its own between sessions", not "it calls a
model". That matters because:

- The app's whole promise is *no cloud* — "no cable, no phone app, no cloud".
  A feature that sent anything about the person's shoots to an API would
  contradict the product.
- Footage is the person's data (root `CLAUDE.md` rule 3). Clip names, folder
  names and shoot dates are footage metadata.

If an actual model-backed assistant is wanted later — "find the clips from the
Tuesday shoot" in plain language — that is a **different feature** with a
different privacy story, and it should get its own design. This one is
deliberately boring so it can ship without one.

## What already exists

Do not rebuild any of this.

| Thing | Where | What it holds |
| --- | --- | --- |
| Copy ledger | `.osmorelay-copied.json` in each save folder | `"Camera\|remote/path"` → `{local, bytes, sha256?}`. Stops a clip being copied twice. |
| History | `src-tauri/src/camera/history.rs` | folds those ledgers into totals per camera, folder and shoot month. Read-only, derived. |
| Settings | `places.rs` → `settings.json` in the app data folder | one destination, recent folders, sort mode |
| Cloud ledger | `cloud-ledger.json` | each file sent to each destination once, by content |

The gap: **settings are global, but behaviour is per camera.** Someone with a
Pocket 4 for vlogs and an Action 5 on a helmet wants two different save
folders and probably two different ways of sorting, and today the second camera
inherits whatever the first one left behind.

## What it remembers

One profile per camera, keyed on the camera's stable id (the same id the
picker and the pairing identity use), holding only choices the person made
themselves:

```jsonc
{
  "version": 1,
  "cameras": {
    "<camera id>": {
      "model": "Osmo Pocket 4 Pro",
      "last_seen": "2026-11-07",
      "destination": "/Users/me/Movies/Offload/Pocket",   // chosen, not defaulted
      "sort_mode": "day_and_quality",
      "verify_copies": true,
      "cloud_destination": "<destination id>",
      "sessions": 14
    }
  }
}
```

Rules on the shape:

- **Only explicit choices.** A value is written when the person changes it
  while that camera is connected — never inferred from a default they left
  alone. One correction is a data point; silence is not.
- **No clip names, no paths from the card, no shoot dates.** Those are
  footage metadata and the history module already derives what is needed.
- **`version` is checked on read.** An unknown version is ignored, not
  migrated in place, so a newer build cannot be poisoned by an older one.

## Where it lives

`<app data>/memory.json`, beside `settings.json`, owned by a new
`src-tauri/src/camera/memory.rs` with the same shape as `places.rs`: a struct
over a file path, every write atomic (temp file plus rename), every read
tolerant of the file being absent or corrupt.

**Never in a save folder.** Save folders hold footage and the copy ledger; the
app's own state does not belong there, and rule 3 says we do not write things
into them that the person did not ask for.

## How it behaves

The rule is **offer, never apply.**

1. The person picks a camera they have used before.
2. The save dialog opens pre-filled with that camera's remembered folder and
   sorting, with a line saying why: *"Where your Pocket 4 Pro went last time."*
3. A single control resets to the global default, and using it is itself a
   correction worth remembering.

What it must never do:

- **Never start a copy on its own.** Nothing about remembering a folder
  justifies acting without the person pressing the button.
- **Never change where a copy is going mid-job.**
- **Never silently resurrect a folder that has gone** — an external drive that
  is not mounted. Offer the default and say the remembered one is not
  reachable, the way `history.rs` already reports unreachable folders rather
  than skipping them.
- **Never make a suggestion that cannot be explained in one line.** If the
  reason does not fit, the rule is too clever.

## What the person can see and do

Settings gets one section, *Remembered*, listing each camera with its
remembered folder and sorting, a **Forget this camera** button per row and
**Forget everything**. Forgetting is immediate and total — the file is
rewritten without that entry, not flagged as deleted.

That section is also the honest answer to "what does it know about me": the
whole of the memory is on one screen, in the words the person chose.

## Build order

1. `memory.rs` with the file, the `version` check, atomic writes, and tests
   against a temp folder and the demo camera (rule 2 — never the person's
   machine).
2. Read path only: the save dialog pre-fills, nothing is written yet.
3. Write path: record a correction when the person changes folder, sorting or
   verify while a known camera is connected.
4. The *Remembered* section and the two Forget buttons.
5. Only then, anything cleverer.

Steps 1–2 are useful on their own: a pre-filled dialog with an empty memory
behaves exactly as today.

## Open questions

- **Keying.** The camera id is stable for a paired body, but is it stable
  across a factory reset? If not, a reset camera looks new and inherits the
  default — acceptable, but worth confirming against `pairing.rs`.
- **Two computers.** Memory is per install, like settings. Syncing it would
  need the cloud account that paid plans already have; out of scope here.
- **Does `verify_copies` belong per camera** or stay global? It is a cost
  (about a second per gigabyte), and the answer may be "always on for the
  camera I trust least", which argues per camera.
