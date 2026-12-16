---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - Native-target magenta captures show no unexplained interior clear samples in the cave, camera-step, grazing, chunk-border and level-border views
  - No new fringes, flicker, light leaks or lost openings against a conforming reference; the owner judges the look
  - The suite, dispatched CI and the existing light checks (enclosed-sky, glow-cave, glow-cave-day, glow-beam, glow-beam-coarse, darkened-terrain) pass, unrelaxed
  - A measured scenarios run on the reference machine against main shows terrain GPU p99 and the frame budgets held
---

# task/terrain-pinholes

## Purpose
The owner sees sky-coloured single-pixel specks on terrain (screenshot on the shelf, white-pixels/). Investigation (branch task/white-pixels, debug only) traced the reproduced specks to T-junctions from greedy merging in Mesher::merge; astra's review (white-pixels-review-r1) holds the cause well supported but not proven for the owner's screenshot, and prefers an exact fix: unmerged or conforming meshes over expanding quads.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
1. Measure option 2 (no greedy merging) with production page budgets, coarse transitions included: runs drawn and a scenarios deploy against main. 2. If it fits, prefer it; else evaluate conforming splits (option 3). Expansion (option 1) only as an owner-accepted compromise. Read white-pixels-review-r1 (scratchpad, copy to Evidence).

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
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
