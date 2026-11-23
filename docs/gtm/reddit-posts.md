# Reddit post drafts

For PLAN.md #23 (§5f). Four drafts, in the order to use them:

| # | Draft | Where | When |
| --- | --- | --- | --- |
| 1 | Problem question, no product | r/osmopocket, then r/djiosmo | **Now.** Needs nothing deployed |
| 2 | Beta tester call, with disclosure | r/osmopocket, r/djiosmo | When the download works (#15) |
| 3 | Mac app launch | r/macapps | **Hold** until the app is Developer ID signed and notarized, and paid plans work |
| 4 | Reply to an existing thread | Threads asking how to get footage off wirelessly | Any time, sparingly |

## What Reddit already shows (searched 2026-11-12)

People already ask for this, in their own words:

- *"hate the fact that you have to plug it in, and the transfer speeds for
  videos are so goddamn slow"* (r/osmopocket, Pocket 3)
- *"Can I transfer the footages to my Computer WIRELESSLY WITHOUT MY PHONE"*
  (r/dji, someone deciding whether to buy an Action 6)
- *"What is the most convenient way to transfer footage?"* (r/osmopocket,
  new Pocket 4P owner)
- An Action 5 Pro owner reports about 32 MB/s **over the cable**.

Other developers have posted here, and the subs accepted it:

- **Pocket+** (webcam control, $14.99/yr or $39.99 lifetime): 41 points and
  52 comments in r/osmopocket. Its r/macapps post uses Disclosure / Problem /
  Comparison / Pricing / Trust, and its trust line leads with "Developer ID
  signed and notarized".
- **Pocket File Manager**: a **free** Mac App Store app, no account, copying
  from Pocket 3/4/4P over the camera's Wi-Fi. That is Offload's core job.
  It asks you to join the camera's Wi-Fi yourself, and covers the Pocket line
  only. Its posts drew little response (9 points, 5 comments).

So: the pain is real, developer posts are welcome when they're open about it,
and a free app already does a basic version. Every post below has to say
honestly what Offload does that the free option doesn't.

## Before any post

- [ ] Read the subreddit's sidebar rules for self-promotion, flair and
      posting limits. Some only allow it in a weekly thread. Rules change;
      check on the day.
- [ ] Post from your own account, and say you're the developer (drafts 2–4).
- [ ] One subreddit per day, not a same-day cross-post blast.
- [ ] Be there for the first few hours to answer every comment.
- [ ] Never ask anyone to upvote. Reddit treats that as vote manipulation.
- [ ] Fill in the `[brackets]`.

What to record for each post, to judge it:

| Post | Sub | Date | Upvotes | Comments | Comments describing their workflow | DMs or beta sign-ups |
| --- | --- | --- | --- | --- | --- | --- |
| | | | | | | |

Count the comments that describe how people do it today. They're the
research. Upvotes are vanity.

---

## Draft 1: the problem question (no product)

**Where:** r/osmopocket. A version for r/djiosmo below.
**Purpose:** hear how people do it today, in their words, and find interviewees.
**Rule:** this post does **not** mention Offload. If someone asks "are you
building something?", say so plainly in a reply. Don't leave a disguised ad.

**Title options** (pick one):
- How do you get footage off your Pocket at the end of a shoot?
- What's your workflow for getting Pocket footage onto your Mac?
- Cable, card reader or Mimo: how do you move footage off your Pocket?

**Body:**

> I shoot on a Pocket 4 Pro and edit on a Mac, and the step between those two
> is the part I like least. Plugging in, waiting, then sorting clips into
> folders before I can start cutting.
>
> I'm curious what everyone else does:
>
> - Cable, card reader, Mimo to your phone first, or something else?
> - How long does it usually take you?
> - Do you sort or rename clips afterwards, or just dump them in one folder?
> - Anything you tried and gave up on?
>
> Especially interested if you shoot a lot (vlogging, travel, client work)
> and do this several times a week.

**Afterwards:** reply to everyone with a genuine follow-up ("how long does
the card reader take for a full day's footage?"). Only message people who
replied, and only to ask for a 20-minute chat (the recruiting message in
`interview-script.md`). No mass DMs.

**r/djiosmo version:** swap "Pocket 4 Pro" for your Action model, or open
with: *"For those of you shooting on an Action 5 Pro / 6 or Nano and editing
on a computer…"*

---

## Draft 2: beta tester call (with disclosure)

**Where:** r/osmopocket, and later r/djiosmo for Action owners.
**When:** only once someone can actually download the app (#15). A beta call
that leads to a broken download wastes the one first impression.

**Title:** I built a Mac app that copies Osmo footage straight from the camera
over its own Wi-Fi. Looking for 10 beta testers

**Body:**

> Disclosure: I'm the developer. Not affiliated with DJI.
>
> **The problem:** getting footage off my Pocket 4 Pro meant a cable or Mimo,
> then sorting clips into folders by hand before I could edit.
>
> **What Offload does** (Mac):
>
> - Pairs with the camera over Bluetooth (you approve it once on the camera),
>   switches on the camera's Wi-Fi itself, and joins it. No phone, no cable,
>   no Mimo.
> - Shows what's on the internal storage and the SD card, and you pick what
>   to copy. Anything already copied is skipped.
> - Copies at full quality into folders by shoot day and by quality (like
>   `4K 60fps Landscape`), so clips are sorted before you open the folder.
> - Pause and resume; an interrupted file picks up where it stopped. It only
>   reads from the camera and never overwrites anything on your Mac.
>
> In my test it copied at about 37 MB/s from a Pocket 4 Pro to a MacBook.
> That's one camera and one run, so I'd love numbers from yours.
>
> **Honest limits:**
>
> - Tested end to end on a **Pocket 4 Pro** only. Pocket 3, Pocket 4,
>   Action 4, Action 5 Pro, Action 6 and Nano are on the supported list but
>   need testers. That's partly what this beta is for.
> - Mac only for now. Windows is in early access; Ubuntu is coming.
> `[If the build is still self-signed: "The beta build isn't notarized yet,
> so macOS will warn the first time you open it (System Settings → Privacy &
> Security → Open Anyway). That's fixed before the public release."]`
>
> **vs. what's out there:** Pocket File Manager is a nice free app that
> copies over the Pocket's Wi-Fi; you join the camera's network yourself.
> Offload turns that Wi-Fi on and joins it for you, works with the Action and
> Nano too, and sorts clips as they land. The cable is still the simplest
> route if you don't mind plugging in.
>
> **Looking for:** 10 people with a Mac and one of the cameras above, willing
> to try it on a real card and tell me what broke. Free during the beta.
> Comment with your camera model, or sign up here: `[offload.live link]`

**Notes:**
- Name the competitor fairly and briefly. Attacking it reads badly, and the
  people who use it are in the thread.
- Keep the speed claim to the one measured run. Don't write "faster than the
  cable": one user reports about 32 MB/s over the cable on an Action 5 Pro,
  but that's a different camera and a single report.

---

## Draft 3: r/macapps launch (hold)

**Hold until:** Developer ID signed and notarized, the download works, and
paid plans work. r/macapps readers check trust details first, and the
established format puts them in a section of their own.

**Title:** Offload: copy DJI Osmo footage to your Mac over the camera's own
Wi-Fi, sorted by day and quality

**Body:**

> **Disclosure:** I'm the developer, [your name], an independent developer.
> [link to you]
>
> **Problem:** DJI Osmo cameras want you to use a cable or the Mimo phone
> app to get footage off. If you edit on a Mac, that means plugging in or
> going through your phone, then sorting clips by hand.
>
> **What it does:**
>
> - Pairs over Bluetooth, switches on the camera's Wi-Fi and joins it
> - Lists internal storage and SD card; pick clips; skips what's already copied
> - Full-quality copies into folders by shoot day and quality
> - Pause and resume; never overwrites; only reads from the camera
> - Optional: check every copy against what the camera sent
>
> **Comparison:**
>
> - *DJI Mimo:* the official route and great for editing on the phone, but
>   it goes through your phone.
> - *Cable or card reader:* simple and reliable, but you plug in each time.
> - *Pocket File Manager:* free and lightweight for the Pocket line; you join
>   the camera's Wi-Fi yourself. Offload does the pairing and joining, covers
>   the Action and Nano as well, and files clips as they land.
>
> **Pricing:** `[final pricing, including what happens after the free month]`
>
> **Trust:** Developer ID signed and notarized. No account needed to copy.
> Your footage never leaves your Mac unless you turn on cloud backup to your
> own storage. The app's only other network use is checking for updates, and
> sending feedback when you choose to. `[privacy policy link]` `[terms link]`
>
> **Supported:** `[only models verified by then]`. Mac now; Windows `[status]`.

**Before posting,** confirm that every line in "What it does" and "Supported"
is true of the build people download that day. The site's claims check
(`npm run check:claims` in offload-site) covers platforms; this post's
camera list needs checking by hand.

---

## Draft 4: replying to an existing thread

**Where:** threads like *"Can I transfer to my PC wirelessly without my
phone?"* or *"Fastest way to get videos off the Pocket?"*
**Rule:** answer the question first, including the free options. Mention
Offload once, with disclosure. At most one such reply per thread, and not in
every thread you see.

> A few options, depending on what you edit on:
>
> - **Cable / card reader:** simplest. A card reader is often the fastest if
>   you shoot to SD.
> - **Mimo:** goes through your phone first, so it's slower for big files.
> - **Straight to a Mac over the camera's Wi-Fi:** possible with a couple of
>   Mac apps. Pocket File Manager is free for the Pocket line.
>   Disclosure: I make another one, Offload, which pairs over Bluetooth, turns
>   the camera's Wi-Fi on for you and sorts clips by day and quality. It's in
>   beta, Mac only for now: `[link]`
>
> If you're on Windows, the cable or a card reader is your best bet today.

For a Windows asker, the honest answer is the cable: Offload's Windows build
hasn't copied from a camera yet. Saying so builds the trust the beta call
depends on.
