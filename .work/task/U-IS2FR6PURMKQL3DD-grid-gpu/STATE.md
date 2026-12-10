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
Overdraw chosen (Evidence): measure the tip, walkers interleaved with main in more rounds, and the frame run for one carrier; seven carriers shot by night before and after; the suite and CI.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- How measured: `mise run deploy U-IS2FR6PURMKQL3DD walkers`, bare, each build from a clean clone under /scratch (main at 24332ec7 in `U-IS2FR6PURMKQL3DD-main`; each probe a commit of its own, not kept), alternating with main; every run exit 0; GPU AMD VERDE (radeonsi, ACO), Mesa 25.0.7, 1920 x 1080. Walkers measures nothing, so it waits for no quiet machine and is never void; the reference machine's load average before each run is read over ssh. Each run's logs: `/scratch/agent1/mork/U-IS2FR6PURMKQL3DD-runs/<round>-<checkout>-<time>/`, the figures gathered in `summary.txt` there. p99 in ms.
- Candidate 1, terrain's pages drawn nearest first (probe 86ff2798), two rounds: terrain 6.21 and 6.14 against main 7.42 and 7.42 (main's first run 7.55); GPU 13.1 and 12.3 against 14.7 and 13.6 (14.4); actors 4.6 and 3.5 against 4.6 and 3.6. Overdraw is real in walkers' views: the carried loop ran for fragments a nearer face then covered.
- Candidate 2, a light also passed over by its lit box, with margins cut to what the reads reach (probe 77da9121), two rounds: terrain 7.78 and 7.80 against main 7.42 and 7.47; GPU 14.8 and 14.8 against 13.6 and 13.9. Worse: the merged grids' lit boxes cover walkers' close-up view, so the second test costs every fragment and passes over few. Dropped, and with it a cut that worked out a face's reads only where some light reaches (219fddbc, not measured), which the same coverage leaves idle.
- Candidate 1 with the actors drawn before terrain (probe fe7caf36), two rounds (load before 2.8 to 5.6, the previous run's clients): terrain 5.73 and 5.60 against main 7.61 and 7.66; GPU 11.7 and 11.3 against 13.6 and 13.9; actors 4.25 and 3.89 against 3.57 and 3.76 (main 3.6 to 4.7 over all its runs). Inside both budgets with the picture unchanged, so candidate 3, a visual trade, is not needed.
- The picture: drawing order changes no pixel but where two faces lie at one depth; terrain now passes its depth test only strictly nearer, so an actor still wins where it meets terrain, as it did drawn last, and terrain's own faces never overlap at one depth.
- CPU: the frame thread's terrain-upload scope, which holds the cull and its sort, p50 160 and 175 us against main 119 to 166, p99 656 to 679 against 568 to 647: within main's spread in walkers.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the world draws its actors first and terrain's pages nearest first, terrain strictly nearer in its depth test, so a carried light's fragment loop runs for few hidden fragments without a pass more or a change to the picture (refs `client/src/window_main.c#draw_world`, `client/src/terrain.c#list_seen`)
- [ ] learning: in walkers' close-up views on the reference machine, terrain's overdraw cost about 1.9 ms of its p99 under two view-covering carried grids; testing each light by its lit box as well cost about 0.35 ms more than it saved, as merged grids' boxes cover the view (refs `client/src/carried.h`, the carried loop's test)
- [ ] process: the build host the agents moved to (D-RU5OXNOXJ2EKDEIZ) has `MORK_DEPLOY_HOST` but no `MORK_DEPLOY_LOCK`, so every deploy from it fails at once; `mise run setup` (or `doctor`) could say so before a unit plans a measurement

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the first deploy (walkers, main) stopped on the host's unset `MORK_DEPLOY_LOCK`; held for the lead
- 2026-12-10 owner set MORK_DEPLOY_LOCK on the build host; released
- 2026-12-10 candidates 1 and 2 measured, with the actors drawn first beside 1; overdraw chosen
