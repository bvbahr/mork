---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The owner has set the frame rate and render resolution rob1 must hold
  - A decision records the budgets on rob1 (client frame CPU and GPU, server tick, memory per process and session, bandwidth per player, startup and join), each naming how it is measured
  - The founding spikes' rob1 numbers are placed against the budgets, naming which gaps must close inside shared-world
---

# task/budgets

## Purpose
The yardstick every slice measures itself against (D-N7G7P7MV55V2NHX2), set on the reference machine (D-RT4GMB2MWNBOLGCO).

## Scope
In: the budgets on rob1 as one decision, and the spikes' numbers placed against them.
Out: closing the gaps; that is the backlog's and the slices' work.

## Context & constraints
Plan item 2 in the milestone's PLAN.md.

### Origin
Promoted from backlog: B-7527E3UPP5BZY33U Record the game's performance budgets on the reference machine

### Why
Perf gaps need a yardstick (D-N7G7P7MV55V2NHX2). The spikes measured terrain, actors and UI on the RTX 3080 Ti, turd1's Iris Xe and the rob1 reference (Radeon HD 8890M); on rob1 terrain plus crowd already take about 13 ms of GPU time.

### Notes
The owner may adjust the reference target, and optimisations may move the numbers first. Budgets to set: client frame (CPU and GPU), server tick, memory, bandwidth per player, startup.


## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Owner (BR) answered the budgets sheet: 60 fps on rob1, world rendered at 1280x720 and scaled to the screen. Budgets drafted from that as D-CBCY4M2MH23FPM7A (proposed), with the spikes' rob1 numbers placed against them in its Consequences.
- Owner (BR) accepted the drafted budgets as they stand (sheet 2026-12-04-budgets-accept); D-CBCY4M2MH23FPM7A is accepted

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: the budgets on rob1 → D-CBCY4M2MH23FPM7A
- [x] perf: done: budgets set and the spikes' rob1 numbers placed against them. Not done: measuring memory, bandwidth and join, which have no code yet. Gaps: terrain (B-32BZUWP7VQ3M5PNZ) and main-thread remeshing (B-H3LI5JQDJXQXSKY3) close inside shared-world; the crowd (B-H4A3HQP4RZLBSDJG) is horde's.

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
