---
phase: initialize
parent: U-CK4FWCSFXCHETKT3
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The core keeps every live page in its chunk's sector (core/src/pages.rs), laid in the session block from mesh_pages and resident_chunks, and MorkTerrain hands out the sectors and next_live in place of the flat live list, its doc stating the contract
  - The client's cull tests each sector's box (its high corner from its last chunk) through frustum_may_see, then each chunk once, then its pages; terrain_upload checks the counts and the walk is bounded; the reason is in the code
  - unit-test's terrain_cull_test.c lists the same runs, ring by ring, as the page-by-page cull kept there as the oracle, over a scripted view, and shows pages added in sectors behind the camera add none to the pages examined; a pages.rs test holds the grouping's contract under churn; the server tests' support asserts it on the real view
  - 'The docs naming the live list follow the change, the records whose refs move are reported to the lead, and a perf: Harvest line accounts for the task'
  - mise run check and mise run test pass
---

# task/sector-cull

## Purpose
The tracer of slice/terrain-cull: the core keeps the live pages grouped in sectors of 4 chunks and the client culls sectors, then each chunk once, then its pages, so the cull no longer tests every live page each frame (the slice's DESIGN.md and PLAN.md, task 1).

## Scope
In: the parent's PLAN.md, task 1: the core's grouping, the C API's view, the client's cull and its tests, the docs that name the live list, an unjudged build-host look.
Out: the judged runs and the shots (task 2); the next levers in the parent's DESIGN, Risk.

## Context & constraints
The parent's DESIGN.md holds the why: the sector's box and its rounding, what the client checks, static allocation (D-PSG42SGCEEZ762OS). What is drawn must not change, and the oracle stays in the test, not the client.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Opened, not started: the next step is its initialize gate, then the core's grouping first (the parent's PLAN.md, task 1). No question waits on the owner.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
