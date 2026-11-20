# Customer interview script

For PLAN.md #23 (§5f), assumptions 1 and 2: do DJI-on-Mac creators feel this
pain often enough to switch, and what would they pay for?

**Rule for the whole call: ask what they did, not what they would do.**
"Would you use…" and "would you pay…" get polite yeses that predict nothing.
Recent, specific stories and money already spent are the evidence.

---

## 1. Who to talk to

Aim for 8–10 calls. At least 6 should match the first customer; the rest are
useful contrast.

| Must | Nice | Contrast (1–2 calls) |
| --- | --- | --- |
| Owns a DJI Osmo Pocket 3/4/4P, Action 4/5 Pro/6 or Nano | Posts video somewhere (YouTube, Instagram, client work) | A Windows user, to hear what they do instead |
| Edits on a Mac | Shoots several times a week | Someone who tried Pocket File Manager or another Mac app |
| Copied footage off the camera in the last 2 weeks | Has a NAS or other storage | |

### Screener (send before booking)

1. Which camera do you shoot on?
2. What do you edit on (Mac, Windows, iPad, phone)?
3. When did you last get footage off the camera, and how?
4. Roughly how often do you do that in a week?

Book if 1 is a supported DJI model, 2 includes a Mac and 3 is within two weeks.

### Recruiting message (Reddit DM or X)

> Hi [name], I saw your post about [getting footage off your Pocket / transfer
> speeds]. I'm building a Mac app for exactly that, and I'm talking to a few
> Osmo owners about how they move footage today. Not selling anything on the
> call: 20 minutes, about what you actually do now. Would you be up for it
> this week? Happy to give you early access to the app afterwards if you want
> it.

Keep it short, say why you're writing to *them*, say it isn't a sales call,
and offer something useful (early access) without making it the reason.

---

## 2. The call (20 minutes)

### Open (2 min)

> Thanks for doing this. I'm trying to understand how people get footage off
> their camera and onto their computer, so I'll mostly ask about what you've
> done recently. There are no right answers, and nothing you say will hurt my
> feelings: what doesn't work is the most useful thing to hear. Is it OK if I
> take notes [or record, for my notes only]?

Get a clear yes before recording.

### The last time (8 min): the core of the call

1. **Walk me through the last time you got footage off your camera.** Start
   from when you stopped shooting.
   - Where were you? What did you plug in or open?
   - How long did it take, start to finish?
   - What did you do while you waited?
2. What happened to the files after that? Where do they live now?
3. What was the most annoying part of that?
   - Probe: *Why was that annoying? What did it cost you: time, a missed
     upload, a dead battery, a full phone?*

If they can, ask them to share their screen and show the folder where the
footage ended up. What people do shows more than what they say.

### How often and how much it matters (3 min)

4. How often does that happen in a normal week?
5. Has it ever gone wrong? Lost a clip, run out of space, had to do it twice?
   - Probe for the worst time: *What happened? What did you do?*

### What they've tried (4 min)

6. What have you tried to make it better?
   - Listen for: DJI Mimo, a USB cable, a card reader, AirDrop from the phone,
     LocalSend, a cloud folder, **Pocket File Manager**, other Mac apps.
   - For each: *Why did you start? Why did you stop, or why do you keep using
     it?*
7. Is your footage backed up? How, and how often?

### Money already spent (2 min)

8. **Have you paid for anything to make this part easier?** A card reader,
   a faster card, an app, cloud storage, a NAS. What was it, and roughly how
   much?
   - If they paid for an app: *What made it worth paying for?*
   - If nothing: *Why not, do you think?* (Not "would you pay".)

### Close (1 min)

> That's really helpful, thank you. Two last things: is there anyone else you
> know with an Osmo who'd be up for a chat like this? And I'm opening a small
> beta of the app; would you like to be in it?

The beta is offered **after** the questions, so it can't colour the answers.

---

## 3. What not to do

| Don't | Why | Do instead |
| --- | --- | --- |
| Pitch Offload in the first 18 minutes | They start agreeing with you | Hold any demo for the very end, and only if they ask |
| Ask "would you use / pay for…" | Hypothetical yeses predict nothing | Ask what they did and what they've paid for |
| Ask leading questions ("isn't the cable annoying?") | You hear your own idea back | "What's that part like for you?" |
| Fill silences | The useful bit often comes after a pause | Count to five |
| Defend the product when they criticise | They stop telling you things | "Say more about that" |

---

## 4. Notes template (fill straight after each call)

```
Date / name / camera / edits on:
How they copy today (step by step):
Time it takes, and how often:
Worst moment (their words):
Tried and dropped (and why):
Backed up? How:
Money already spent on this:
Quote worth keeping:
Beta: yes / no      Referral: name or none
```

---

## 5. Reading the results

After the calls, fill one row per person, then check the pass lines from
PLAN.md §5f.

| Person | Pain unprompted? | Within 2 weeks? | Times a week | Paid for anything? | What for | Has storage for backup? | Beta? |
| --- | --- | --- | --- | --- | --- | --- | --- |
| | | | | | | | |

- **Assumption 1 passes** if at least 5 of the 8 describe the pain without
  being prompted, from the last two weeks.
- **The pricing question** (§5f: pay for Offload itself, or only for backup)
  leans to:
  - *Option A* if people describe the copy step as the pain and have
    already paid for something to speed it up (readers, cards, apps);
  - *Option B* if the pain is mild but losing footage worries them and they
    already have a NAS or cloud storage;
  - neither, if most are happy with the cable. That's worth knowing before
    any launch spend.
- A free tool doing the job "well enough" (Pocket File Manager, the cable)
  is the real competition. Note every time someone says it.
