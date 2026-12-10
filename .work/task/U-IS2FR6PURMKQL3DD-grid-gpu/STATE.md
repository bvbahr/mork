---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
awaiting: owner
success_criteria:
  - seven carriers in view sit inside the GPU (14 ms p99) and terrain (7 ms p99) budgets on the reference machine, judged by walkers runs interleaved against main (L-OKVYIDJNZLCOUX5O) on valid measured deploys
  - one carrier costs no more than on main, inside run-to-run spread
  - the never-darker CPU tests and the glow tests still pass; check, the suite and CI green
---

# task/grid-gpu

## Purpose
A carried-light grid covering the view costs terrain less on the GPU, so seven carriers sit inside the budgets

## Scope
In: terrain's and actors' fragment cost per carried light whose grid covers the view, chosen among the candidates by walkers runs on the reference machine; shots of seven carriers before and after.
Out: the merge rule (D-DM4OXZNMGQ7R2LQA), the light jobs' CPU cost, cone lights, the GPU never-darker check (slice/night task 5).

## Context & constraints
- The picture stays never darker than the sim (the CPU tests in `core/src/world/mesh.rs`, held line by line to the shaders) and visually equivalent; a candidate that trades the picture goes to the owner with shots.
- What glow-shade's cuts showed (its closed STATE, `dev-proc dig U-YDHYHDBS33R24GMJ`): the grid reads are not the cost; the per-fragment loop and the work around it are, and each merged grid passes its reach test over nearly all of walkers' close-up view.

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
Held: no measurement can run from the build host. `mise run deploy U-IS2FR6PURMKQL3DD walkers` stops before building with `scripts/deploy.sh: line 58: MORK_DEPLOY_LOCK: MORK_DEPLOY_LOCK names the file every measured run on the target holds exclusively`: the host's config sets `MORK_DEPLOY_HOST` (reachable over ssh) but not `MORK_DEPLOY_LOCK`, which only the host's owner sets. Once it is set: walkers interleaved, main then branch, for each candidate below, cheapest to judge first:
1. Overdraw: terrain's runs drawn near to far, so early depth rejects hidden fragments before the carried loop runs; the picture is the same.
2. A light's test by its lit box (`CarriedLights.reach`, already kept) rather than its distance from the grid's centre, which a merged grid's spread makes pass nearly everywhere.
3. The coarse copy past a distance (one read instead of four): a visual trade, so shots to the owner if only it meets the budgets.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] process: the build host the agents moved to (D-RU5OXNOXJ2EKDEIZ) has `MORK_DEPLOY_HOST` but no `MORK_DEPLOY_LOCK`, so every deploy from it fails at once; `mise run setup` (or `doctor`) could say so before a unit plans a measurement

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the first deploy (walkers, main) stopped on the host's unset `MORK_DEPLOY_LOCK`; held for the lead
