---
created: 2026-12-14
priority: '1'
---

# B-O5JWFV5NJAD2Z6LT Read frame-eyes, frame-walk and the beam runs over the settled leg

## Why
frame-eyes, frame-walk and the beam runs still read whole visits that include the join, so their figures mostly measure loading frames rather than the scene each part is named for (L-IB7KYENKBAM3YMSW). frame-build already reads only the settled leg (`--settle`, task frame-build-settled, 7d95b930).

## Done-when
- each of those runs passes `--settle` to its windowed client and seats, and reads its counts and timings over the settled leg
- their scenarios baselines are re-anchored in the same change, with the old and new figures side by side

## Notes
Moving them changes their baselines, so it is a step of its own, after harness-process S7b has moved frame-players into the harness. A window that tolerates edits (B-DA4DK4U6PXFMSSZW) is not pursued.
- Owner, 2026-12-15, sheet 2026-12-15-owner-gates (settle-baselines = move-once): move them in one step, with a fresh anchor after.
- Deferred pending the owner (2026-12-15 backlog cull): the owner ruled move-once on 2026-12-15 and S7b has landed, but the same night's game-first direction stops new measurement work; the owner says whether the move-once ruling still applies.
- Ruling (2026-12-15, now, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): make the change now, despite the game-first direction: the move-once ruling of 2026-12-15 applies, all three runs to the settled leg in one step with their baselines re-anchored once.
