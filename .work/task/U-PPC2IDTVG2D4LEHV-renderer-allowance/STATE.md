---
phase: finalize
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
A client near its memory allowance never accepts a session it cannot hold: what drawing the actors keeps is counted before the join.

## Scope
In: the arrays of the actors' renderer, their count in the session plan and their line in the frozen-memory report.
Out: resident memory, the core's own heap (B-56DUG4CY5MCM63NZ), the terrain's arrays.

## Context & constraints

### Origin
Promoted from backlog: B-U6L76XBXDWIE2ZFP The client's memory allowance leaves out what the actors' renderer keeps

### Why
The renderer keeps a sphere table per kind and seven arrays the size of the actor capacity (boxes, placements, instances, bounds, beam proofs) from task/lit-draw on, and neither the session planner nor the budget ledger counts them. A client near its allowance can accept a session it cannot hold and fail its allocations after the join.

### Done-when
- The planner and the frozen-memory report count the renderer's CPU storage from the loaded kinds and the actor capacity, once and not again at a rejoin.

### Notes
Review 79's finding 2 (medium), against D-PSG42SGCEEZ762OS and D-VJ4AJBXXRDPTBKNA. client/src/actors_render.c, client/src/actors_scene.c, capi/src/plan.rs, client/src/report.c. Resident memory stays a separate measurement; B-56DUG4CY5MCM63NZ is the core's own heap and another matter.


## Next
Harvested; close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- de199686: the actors' renderer's arrays are one block, counted by the plan and frozen once (3,648 bytes at 16 slots and 104 bones; about 510 KB at 4,096 slots). The coder put in five faults and saw each fail a test. Check, analysis and the suite pass on b0917b25. Review: nothing of medium or above in the change; its low finding (the rejoin check passes with zero bytes) and two faults main has too go to task/actors-rejoin.
- Merged as cfe2c927 with review 79's finding 2. The branch's CI (51277139535) on the same tree and the named suite passed. Main's first CI run (51279924930) stopped at the check's time budget, 177 s of 60 on a slow runner with every check passed, before its suite; it was started again.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: what the client holds of its own for drawing is counted too → D-VJ4AJBXXRDPTBKNA
- [x] backlog: the frame runs' list of reported memory lacks `actors`, and the terrain's arrays are in no line of the report
- [x] learning: scripts/unit-test.sh runs the binary already built → dropped, the script says so
