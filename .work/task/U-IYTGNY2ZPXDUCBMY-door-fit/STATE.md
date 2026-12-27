---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - On the new ground a hunter takes every door its body passes through, on a slope and under a tight lintel too, and none that it cannot get to or through
  - The most boxes of ground a hunter that holds a door has judged in a tick is stated, and a test counts it
  - On the old ground no choice of a door changes, and a siege on the new ground judges doors at no more than a tenth more sweeps a tick than the 1335 of 4ac556e4e
---

# task/door-fit

## Purpose
A door on the new ground is judged by the room the body itself takes on its way there and through, so that a hunter on a slope doesn't refuse a door it can walk through, nor try one it can't.

## Scope
In:
- what `server/src/spacing/door.rs` judges on faceted ground when a door is chosen and while it is held: the way along the wall, the approach, the doorway
- a plant's crown over the body's rear, which the lifted sweep may miss
Out:
- which door is picked, how it is held and walked to
- the old ground's search

## Context & constraints
- Split off from task/hunters-on-facets (U-RNPG23UNQS2X45VN) by the review's rule: its fix round closed all six findings and brought in a new one of medium weight. Each set of columns or layers that the body fills at once is now judged together, which is right, but as whole voxels, half a metre each. On a slope of 1 in 2 that asks for up to 15 cm more headroom than the body needs.
- The branch starts from that unit's tip, and the two go into task/building-plans together.
- The rules of doors: D-DWQJH3EAM7R2VTTS.


## Next
The second step is built, pushed (a27d2f799) and reviewed (`briefs/door-fit-turn-review-astra.md` on the shelf): the way in is judged from the places a hunter turns in at, and it goes to one that is free. The review found two mediums on unusual ground: the press takes the body into the wall before it is where the way in is free, and a gully across the opening is freest in its middle, which isn't asked. Their one fix round is under way (`briefs/door-fit-turn-fixes.md`), then one check of the fixes. After that this and the hunters go into task/building-plans together.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 695f71aa9, 2026-12-27: 2398 core and server tests pass. The check and the walk agree on the lowest lintel to within 1 cm on ground sloping towards, away from and along the wall, five cases. A hunter that holds a door has at most 17 boxes judged, counted by a test. The siege bench's sweeps for doors are 889 a tick (1335 before), and of 48 hunters 40, 48, 40, 40, 35 and 28 get through its six scenes, as before.
- The review: `briefs/door-fit-review-astra.md` on the shelf; the check of its fix, `door-fit-fixes-review-astra.md`. At 3444ecec7: 2399 tests, the siege's six counts unchanged, 892 sweeps for doors a tick.
- 07ff49d73, 2026-12-27, the second step: 2401 tests of core and server; of walls facing each way on ground sloping along them, headroom in steps of 1 cm, no hunter stays outside where 3 cm of the opening or more lets it through, and none drops a door before the wall (more than half stayed outside at 3444ecec7). Level ground is as it was. The siege's six counts are unchanged, 959 sweeps for doors a tick (at most 1470).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: a body as wide as the opening less a skin never lines up with it (`Span::aligned`'s tight branch): one of 0.5 m radius stays before a 1 m door. No kind that looks for doors is that wide today
- [ ] backlog: a tree behind a hunter can veto a clear door: the first box of the way is asked against its trunk with corners that the body doesn't fill
