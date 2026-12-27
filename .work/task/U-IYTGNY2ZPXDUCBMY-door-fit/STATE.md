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
The brief is `briefs/door-fit.md` on the shelf. It is first for the next free slot. Then one review of its own, by astra, and it goes into task/building-plans with the hunters.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
