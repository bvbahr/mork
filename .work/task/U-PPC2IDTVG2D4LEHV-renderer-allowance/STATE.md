---
phase: execute
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - The planner and the frozen-memory report count the renderer's CPU storage from the loaded kinds and the actor capacity, once and not again at a rejoin.
---

# task/renderer-allowance

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-U6L76XBXDWIE2ZFP The client's memory allowance leaves out what the actors' renderer keeps

### Why
The renderer keeps a sphere table per kind and seven arrays the size of the actor capacity (boxes, placements, instances, bounds, beam proofs) from task/lit-draw on, and neither the session planner nor the budget ledger counts them. A client near its allowance can accept a session it cannot hold and fail its allocations after the join.

### Done-when
- The planner and the frozen-memory report count the renderer's CPU storage from the loaded kinds and the actor capacity, once and not again at a rejoin.

### Notes
Review 79's finding 2 (medium), against D-PSG42SGCEEZ762OS and D-VJ4AJBXXRDPTBKNA. client/src/actors_render.c, client/src/actors_scene.c, capi/src/plan.rs, client/src/report.c. Resident memory stays a separate measurement; B-56DUG4CY5MCM63NZ is the core's own heap and another matter.


## Next
- Built and reviewed on task/renderer-allowance (de199686). It merges after edit-burst, with review 79's finding 2. One conflict with main waits in core's capi plan.rs, in the test of what bound a plan that does not fit: keep the branch's figures and main's two texts.
- Then harvest and close; actors-rejoin, built on it, follows.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- de199686: the actors' renderer's arrays are one block, counted by the plan and frozen once (3,648 bytes at 16 slots and 104 bones; about 510 KB at 4,096 slots). The coder put in five faults and saw each fail a test. Check, analysis and the suite pass on b0917b25. Review: nothing of medium or above in the change; its low finding (the rejoin check passes with zero bytes) and two faults main has too go to task/actors-rejoin.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
