---
phase: finalize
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
Every criterion has its evidence; finalize is the lead's.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- How measured: `mise run deploy U-IS2FR6PURMKQL3DD walkers`, bare, each build from a clean clone under /scratch (main at 24332ec7 in `U-IS2FR6PURMKQL3DD-main`; each probe a commit of its own, not kept), alternating with main; every run exit 0; GPU AMD VERDE (radeonsi, ACO), Mesa 25.0.7, 1920 x 1080. Walkers measures nothing, so it waits for no quiet machine and is never void; the reference machine's load average before each run is read over ssh. Each run's logs: `/scratch/agent1/mork/U-IS2FR6PURMKQL3DD-runs/<round>-<checkout>-<time>/`, the figures gathered in `summary.txt` there. p99 in ms.
- Candidate 1, terrain's pages drawn nearest first (probe 86ff2798), two rounds: terrain 6.21 and 6.14 against main 7.42 and 7.42 (main's first run 7.55); GPU 13.1 and 12.3 against 14.7 and 13.6 (14.4); actors 4.6 and 3.5 against 4.6 and 3.6. Overdraw is real in walkers' views: the carried loop ran for fragments a nearer face then covered.
- Candidate 2, a light also passed over by its lit box, with margins cut to what the reads reach (probe 77da9121), two rounds: terrain 7.78 and 7.80 against main 7.42 and 7.47; GPU 14.8 and 14.8 against 13.6 and 13.9. Worse: the merged grids' lit boxes cover walkers' close-up view, so the second test costs every fragment and passes over few. Dropped, and with it a cut that worked out a face's reads only where some light reaches (219fddbc, not measured), which the same coverage leaves idle.
- Candidate 1 with the actors drawn before terrain (probe fe7caf36), two rounds (load before 2.8 to 5.6, the previous run's clients): terrain 5.73 and 5.60 against main 7.61 and 7.66; GPU 11.7 and 11.3 against 13.6 and 13.9; actors 4.25 and 3.89 against 3.57 and 3.76 (main 3.6 to 4.7 over all its runs). Inside both budgets with the picture unchanged, so candidate 3, a visual trade, is not needed.
- The picture: drawing order changes no pixel but where two faces lie at one depth; terrain now passes its depth test only strictly nearer, so an actor still wins where it meets terrain, as it did drawn last, and terrain's own faces never overlap at one depth.
- CPU, the sort: with a comparison sort by distance (4d16593d), the frame run's wide views cost the frame thread's terrain-upload scope, which holds the cull, p99 4.6 and 4.1 ms against main 1.9 and 2.0, and the frame p99 5.6 against 3.0 and 3.5; in walkers' close views it stayed within main's spread. Ordering by ring of chunks, a count of each in two passes, brings it back to main's (below), and terrain's GPU gain stands, a ring's pages lying side by side more than behind one another.
- The tip, two to three rounds of each run, interleaved, all exit 0:
  - Seven carriers, walkers (rings, probe 5568ba25): terrain 6.24 and 5.41 against main 7.65 and 7.39; GPU 11.8 and 11.7 against 14.5 and 14.5; actors 3.63 and 4.83 against 4.70 and 4.64; terrain-upload 0.62 and 0.64 against 0.55 and 0.58. Inside both budgets, GPU 14 and terrain 7.
  - One carrier, frame, the standing scenario (base set; the spawn kit's glowstick in the player's hand), measured and valid (others under 1.2 % of the CPU after the quiet wait): with rings, GPU 7.39 and 7.33 against main 8.10 and 7.84; terrain 4.13 and 4.13 against 5.22 and 5.02; actors 0.69 and 0.69 against 0.66 and 0.67, terrain no longer hiding them; frame CPU 3.86 and 3.15 against 3.70 and 3.73; terrain-upload 2.22 and 1.96 against 1.94 and 2.06. No dearer than main past its spread, and cheaper on the GPU.
- Seven carriers by night, software-rendered, before (24332ec7) and after (4d16593d), every viewpoint: http://10.11.1.21:8765/_/s/afezto4jax (row: before http://10.11.1.21:8765/_/s/vrjclxe44n, after http://10.11.1.21:8765/_/s/zzs5nzlapl). Pixels apart by more than 5 of 255, before against after, fewer than main against a second run of itself in every viewpoint (row 13 239 against 60 086, walk 357 660 against 526 186): what differs is the walkers' timing. Ordering by ring changes only which of two pages at one ring goes first, which the depth test makes no pixel of.
- Tests: the carried_picture never-darker tests and the carried light tests, 8 of 8 (`cargo test --release -p mork-core --lib carried`); the glow run (software), `mise run check` and the suite (`mise run test`, 73 to 85 s) pass, on 4d16593d, 9fa7b670 and the review's fixes; CI linux and windows green on 4d16593d (run 48597765575) on 9fa7b670 (run 48600282189) and on bfbf8684 (run 48604422823).
- The review's question, terrain at depth exactly 1.0 now failing its strict test against the cleared depth: that depth is the far plane, the fog's end, where a lit face is faded to the sky, the colour the world target is cleared to, so nothing shows; an unlit face, black at any distance, ends one depth step, about a centimetre, nearer than before.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-U7L7SO3U36QOEKYE): the world draws its actors first and terrain's pages by ring of chunks, nearest first, terrain strictly nearer in its depth test, so a carried light's fragment loop runs for few hidden fragments without a pass more or a change to the picture (refs `client/src/window_main.c#draw_world`, `client/src/terrain.c#list_seen`)
- [x] learning (L-ABW7MWOMT4JOWVFK): in walkers' close-up views on the reference machine, terrain's overdraw cost about 1.9 ms of its p99 under two view-covering carried grids; testing each light by its lit box as well cost about 0.35 ms more than it saved, as merged grids' boxes cover the view (refs `client/src/carried.h`, the carried loop's test)
- [x] learning (L-YI4MHUBTJH6IPEKV): a per-frame comparison sort of the seen pages cost the reference machine's frame thread about 2.5 ms at p99 in the frame run's wide views, unseen in walkers' close ones; an order by ring of chunks costs nothing measurable and keeps the GPU gain, so judge a cull's CPU on a wide view too (refs `client/src/terrain.c#list_seen`)
- [x] perf (in the closing commit): walkers (seven carriers) terrain p99 7.4-7.7 → 5.4-6.2 ms, GPU 14.5 → 11.7-11.8; frame (one carrier) terrain 5.0-5.2 → 4.1, GPU 7.8-8.1 → 7.3-7.4; frame CPU and terrain-upload within main's spread; actors +0.03 ms in frame
- [x] process (B-3EHG4PJT73FIRCUD): the build host the agents moved to (D-RU5OXNOXJ2EKDEIZ) has `MORK_DEPLOY_HOST` but no `MORK_DEPLOY_LOCK`, so every deploy from it fails at once; `mise run setup` (or `doctor`) could say so before a unit plans a measurement

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the first deploy (walkers, main) stopped on the host's unset `MORK_DEPLOY_LOCK`; held for the lead
- 2026-12-10 owner set MORK_DEPLOY_LOCK on the build host; released
- 2026-12-10 candidates 1 and 2 measured, with the actors drawn first beside 1; overdraw chosen
- 2026-12-10 the frame run found the sort's CPU cost in wide views; pages ordered by ring instead
- 2026-12-10 phase execute → finalize
