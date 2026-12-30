---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - On the new ground a door is judged by the very box the walk moves, on a slope and under a tight lintel too, so that the check and the walk agree on what the body passes (where along an opening it turns in is task/door-turn's)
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
Reviewed, checked, and in task/building-plans since 2891b7259, together with the hunters. It goes to main with the new ground, and closes then. Where a hunter turns in on ground sloping along the wall was a second step here; its check left one medium open, so it is a task of its own now, task/door-turn (U-LVNX2CWZTO5SNY22).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 695f71aa9, 2026-12-27: 2398 core and server tests pass. The check and the walk agree on the lowest lintel to within 1 cm on ground sloping towards, away from and along the wall, five cases. A hunter that holds a door has at most 17 boxes judged, counted by a test. The siege bench's sweeps for doors are 889 a tick (1335 before), and of 48 hunters 40, 48, 40, 40, 35 and 28 get through its six scenes, as before.
- The review: `briefs/door-fit-review-astra.md` on the shelf; the check of its fix, `door-fit-fixes-review-astra.md`. At 3444ecec7: 2399 tests, the siege's six counts unchanged, 892 sweeps for doors a tick.
- 2891b7259, 2026-12-27, with the far zombies' turns and the slanted roofs in the same tree: 2446 tests of core and server pass, among them a zombie that goes over a roof and one that breaks through walls of slants, posts and panels; check and analysis pass.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog (recorded with the other small leftovers of zombies on the new ground): a body as wide as the opening less a skin never lines up with it (`Span::aligned`'s tight branch): one of 0.5 m radius stays before a 1 m door. No kind that looks for doors is that wide today
- [x] backlog (recorded with the other small leftovers of zombies on the new ground): a tree behind a hunter can veto a clear door: the first box of the way is asked against its trunk with corners that the body doesn't fill
