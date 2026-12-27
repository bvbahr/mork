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
Built and pushed (695f71aa9); astra has reviewed it. Its fix round runs: the check took a millimetre off each side of the body that the walk doesn't grant, so a hunter whose edge overlaps a jamb by less saw no wall and stood there for good. Then the one check of that fix, which is also asked whether the door on a cross-slope (Harvest) is a low finding, and it goes into task/building-plans with the hunters.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 695f71aa9, 2026-12-27: 2398 core and server tests pass. The check and the walk agree on the lowest lintel to within 1 cm on ground sloping towards, away from and along the wall, five cases. A hunter that holds a door has at most 17 boxes judged, counted by a test. The siege bench's sweeps for doors are 889 a tick (1335 before), and of 48 hunters 40, 48, 40, 40, 35 and 28 get through its six scenes, as before.
- The review: `briefs/door-fit-review-astra.md` on the shelf.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: a door with its lintel inside the opening, on ground that slopes along the wall, is refused where the headroom is within some 4 cm of what the walk needs: the check stands the body where it lines up, and the walk, still moving, turns in a little further down
- [ ] backlog: a tree behind a hunter can veto a clear door: the first box of the way is asked against its trunk with corners that the body doesn't fill
