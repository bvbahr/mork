---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - seven carriers in view sit inside the GPU (14 ms p99) and terrain (7 ms p99) budgets on the reference machine, judged by walkers runs interleaved against main (L-OKVYIDJNZLCOUX5O) on valid measured deploys
  - one carrier costs no more than on main, inside run-to-run spread
  - the never-darker CPU tests and the glow tests still pass; check, the suite and CI green
---

# task/grid-gpu

## Purpose
A carried-light grid covering the view costs terrain less on the GPU, so seven carriers sit inside the budgets

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-WW25B7AYDF52GNDP perf: a carried-light grid covering the view costs terrain less on the GPU, so seven carriers sit inside the budgets

### Why
task/glow-shade merged overlapping carried lights on the CPU, which halved seven carriers' cost on the reference machine (GPU p99 18-19 to 13.95-14.72 ms, terrain 9.3-10.1 to 6.27-7.78 ms), but left them at the budget line (GPU 14, terrain 7; one walkers run of four inside both). A grid covering the view costs terrain about 2 ms p99 however many lights it holds, and the walkers' 24-voxel row is at least 2 grids, so merging alone cannot go further. Owner 2026-12-10 (drive-calls/2026-12-10-glow-merge, seven-at-line: merge-then-gpu): merge now, a follow-up makes a view-covering grid cheaper on the GPU.

### Notes
- Candidates: cheaper sampling per fragment (fewer taps, the coarse copy only past a distance), skipping fragments outside a grid's lit box early, or a smaller grid with the coarse copy carrying the far part.
- Judge with the walkers run interleaved against main on the reference machine (L-OKVYIDJNZLCOUX5O), or in the world/frame scenarios once slice/test-shape lands them.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
