---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-28
success_criteria:
  - placing a player (join, rejoin, respawn) and a mob on the new ground allocates nothing after the start, shown by the counted window of `server/tests/allocation.rs` on new ground
  - it is done before the new ground goes to main
---

# task/placing-room

## Purpose
On the new ground, standing a player or a mob takes room that was set aside at the start, as everything else in play does (D-PSG42SGCEEZ762OS).

## Scope
In:
- the room `StoreFacetGround` (`server/src/actors.rs`) works in: lent by the simulation, sized at the start, counted in the memory the server says it needs
- a chunk of the search's box is made when the search first asks for it, so that a rejoin whose search falls back on the whole height doesn't make every chunk of the columns at once
- a counted window on the new ground: join, rejoin, respawn, a mob the desk places
Out:
- where anybody is stood: every place stays what it was
- main's own ground
- how a square or a chunk is made

## Context & constraints
- A body is at most 4 m wide, so with the voxel past its reach a search looks at two chunks each way at most, over a world 128 chunks high; a rejoin's first look is three chunks along each axis.
- It is built on task/placing-room, from task/building-plans, and merges there.
- The suite has 158 s and is close to it, so the new window is to cost a second or two (D-4DCUEZRCVRYPM5K4).

### Origin
Promoted from backlog: B-TWSXOT5KOSO4GAW2 Placing a player or a mob on the new ground allocates in play

### Why
On the new ground, a player who is let in or respawns and a mob the desk places are stood by `StoreFacetGround` (`server/src/actors.rs`). For each placement it takes a chunk's scratch, a `BTreeMap` of the chunks' ground and the search's cells from the heap, on the sim's thread and in play. The project's rule is that pools are sized from declared capacities and nothing is allocated after the start. Found by the review of task/squares-in-sim's step 5a; older than that step.

### Done-when
- placing a player (join, rejoin, respawn) and a mob on the new ground allocates nothing after the start, shown by the counted window of `server/tests/allocation.rs` on new ground
- it is done before the new ground goes to main



## Next
The coder builds it, tests first; then a review, the gate, and the merge into task/building-plans.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
