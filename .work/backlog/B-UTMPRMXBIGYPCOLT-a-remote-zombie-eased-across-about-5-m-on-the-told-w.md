---
created: 2026-12-16
---

# B-UTMPRMXBIGYPCOLT A remote zombie eased across about 5 m on the told wire

## Why
The owner played the horde demo (8ebe72a6) and passed it. They also saw a zombie lerp between two points about 5 m apart at one point. A zombie walks about 0.1 m a tick, so a 5 m ease means the client eased over a gap in what it was told. Told step 4d snaps a teleport, and that check may not catch a gap left by a stale or untold remote, or a remote re-entering interest. Such a slide would show in every crowd.

## Done-when
- The cause is found and named: which of a gap in the told set, a re-entry into interest, or something else.
- A remote that was out of word long enough to be several metres away is placed at once, not eased, with a test.

## Notes
- Server counters, clean server: told 167,373 of 167,384 actor-ticks in interest, untold 11, shed 0. It is not known which server the slide was seen on.
- Read first: D-BWD3ZZNLOFHRNKOO; `capi/src/remotes.rs#teleported` (told 4d).
- Sheet: drive-calls/2026-12-16-horde-play, question horde-wire, the owner's comment.
