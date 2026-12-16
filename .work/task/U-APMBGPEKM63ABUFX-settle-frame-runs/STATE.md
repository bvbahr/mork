---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - each of those runs passes `--settle` to its windowed client and seats, and reads its counts and timings over the settled leg
  - their scenarios baselines are re-anchored in the same change, with the old and new figures side by side
---

# task/settle-frame-runs

## Purpose
frame-eyes, frame-walk and the beam runs read the settled leg, so their figures measure the scene, not the join

## Scope
In: frame-eyes, frame-walk and the beam runs (frame-beam, -beam-glow, -beam-near, -beam-glow-near, -beams, -beams-coarse) read the settled leg; the scenarios comparison keeps settled and whole-visit frame-eyes runs apart; the baseline is re-anchored once.
Out: frame-players and frame-beam-night, which keep their whole visits; a window that tolerates edits (B-DA4DK4U6PXFMSSZW).

## Context & constraints
frame-build already reads the settled leg and its harness arguments are kept as they were. The budgets in trials.json are absolute and stay. A scenarios run is measured only on the reference machine, whose pinned anchor the lead or the owner moves; a local software-rendered run gives no figures to anchor on.

### Origin
Promoted from backlog: B-O5JWFV5NJAD2Z6LT Read frame-eyes, frame-walk and the beam runs over the settled leg

### Why
frame-eyes, frame-walk and the beam runs still read whole visits that include the join, so their figures mostly measure loading frames rather than the scene each part is named for (L-IB7KYENKBAM3YMSW). frame-build already reads only the settled leg (`--settle`, task frame-build-settled, 7d95b930).

### Done-when
- each of those runs passes `--settle` to its windowed client and seats, and reads its counts and timings over the settled leg
- their scenarios baselines are re-anchored in the same change, with the old and new figures side by side

### Notes
Moving them changes their baselines, so it is a step of its own, after harness-process S7b has moved frame-players into the harness. A window that tolerates edits (B-DA4DK4U6PXFMSSZW) is not pursued.
- Owner, 2026-12-15, sheet 2026-12-15-owner-gates (settle-baselines = move-once): move them in one step, with a fresh anchor after.
- Deferred pending the owner (2026-12-15 backlog cull): the owner ruled move-once on 2026-12-15 and S7b has landed, but the same night's game-first direction stops new measurement work; the owner says whether the move-once ruling still applies.
- Ruling (2026-12-15, now, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): make the change now, despite the game-first direction: the move-once ruling of 2026-12-15 applies, all three runs to the settled leg in one step with their baselines re-anchored once.


## Next
Held for the world.tick regression (hunt32, hunt128, run phases over 8000 us, on main since at least 59b113c99c): no scenarios run can pass, so none can be pinned as the anchor. Once the world is fixed or the owner rules on its budget, one `scenarios` deploy of a commit with this change is pinned (`scripts/scenarios-store.sh pin <id>`, the lead's or the owner's); its frame-eyes will carry the settled leg as 20261216T011923Z-scenarios does.

## Evidence
- Code: frame-eyes, frame-walk, frame-beam, -beam-glow, -beam-near, -beam-glow-near, -beams and -beams-coarse have `settle: true` in `tools/harness/src/run/frame_run.rs`; the harness passes `--settle` to the windowed client and to every seat from that flag (frame-build's per-argument `--settle` dropped for it), and the judge wants only `mesh-job` and `worker-job` (`ui-script` runs before the settle). frame-players and frame-beam-night stay whole-visit.
- Comparison: the report's stamp entry for frame-eyes records `leg: settled` (`Part::leg`), which is part of the setup runs are compared across, so whole-visit entries stay out of the settled run's baseline and anchor and the new anchor stays eligible (`a_run_is_compared_only_with_runs_of_its_own_leg`).
- Harness unit tests 198 pass (definition table, client and seat arguments, guards, the leg); `mise run check` 13 s of 60 s, `mise run analysis` 25 s of 60 s, `mise run test` 125 s of 151 s (warm build; the first try hit the 10 min limit in builds on a heavily loaded host).
- Old figures (anchor run 20261215T220120Z-scenarios, e7f5c39498, whole visit, frame-eyes): gpu.p99 7807 us, frame.p99 1423 us, system.max 1280 us, actors.gpu-share 1852 us, resident 144543744 bytes; connect-to-near-meshed 6235 ms, connect-to-playable 16465 ms. frame-walk and the beam runs have no anchored figures.
- Local software-rendered runs of frame-eyes, frame-walk and frame-beams failed with a timeout (frames of 0.5 s on a heavily loaded host); the unchanged frame-players failed there too, so the settled path was not shown end to end locally. The budgets in trials.json are absolute and unchanged.
- Measured on the reference machine at 6ad2725e (powersave, others 0.0-0.3 % of its CPU): `mise run deploy` of scenarios, run 20261216T011923Z-scenarios, failed on the world part alone (world.tick hunt32, hunt128 and run phases over 8000 us: run.tick.cpu.p99 17151 us). main's own scenario-world run 20261215T232900Z-scenario-world (59b113c99c, before this branch) failed on the same six figures (run.tick.cpu.p99 17407 us), and this change touches no world code, so the breach is not this change's. Every frame part passed its budgets. `stamps.frame-eyes.leg` reads `settled` in that report and no other part has a leg.
- Pin refused: `scenarios-store.sh pin 20261216T011923Z-scenarios` says only a run within every budget anchors. No anchor is pinned, the old one (20261215T220120Z-scenarios) stays whole-visit and no longer compares with settled runs.

| frame-eyes, scenarios | old, whole visit (20261215T220120Z, e7f5c39498) | new, settled (20261216T011923Z, 6ad2725e5e) |
|---|---|---|
| gpu.p99 | 7807 us | 8575 us |
| frame.p99 | 1423 us | 3839 us |
| system.max | 1280 us | 2705 us (90 % of budget) |
| actors.gpu-share | 1852 us | 2254 us |
| resident | 144543744 bytes | 137981952 bytes |

| settled run, `harness run`, same machine and commit | connect-to-settled | frame p99 (thread cpu) | gpu p99 | resident at exit |
|---|---|---|---|---|
| frame-walk | 19805 ms | 4480 us | 8704 us | 142135296 |
| frame-beam | 18856 ms | 4416 us | 10496 us | 146006016 |
| frame-beam-glow | 18778 ms | 3744 us | 8704 us | 142344192 |
| frame-beam-near | 18046 ms | 3616 us | 9984 us | 145887232 |
| frame-beam-glow-near | 18426 ms | 3296 us | 7744 us | 139620352 |
| frame-beams | 18606 ms | 2688 us | 21760 us | 152834048 |
| frame-beams-coarse | 19190 ms | 2432 us | 25856 us | 154345472 |

frame-walk, which has no anchored whole-visit figure, walked 35.25 m over 603 ticks with 600 comparable replays; no old figures exist for the walk and beam runs, so the old column is empty for them. The frame-eyes system.max rose with the join gone, since the settled leg holds the builders' work and not the quiet loading frames; the new anchor, once pinned, is the settled one.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: frame-players and frame-beam-night still read whole visits; the move-once ruling named frame-eyes, frame-walk and the beam runs, and frame-beam-night (a glow-set viewpoint run with one idle seat, no builders) was read as outside it. The owner says whether it moves too.
- [ ] perf: frame-eyes, frame-walk and the beam runs now read counts and timings over the settled leg (`--settle` on the windowed client and every seat), so their figures measure the scene and not the join; the scenarios comparison keeps settled and whole-visit runs apart. Not done: the measured re-anchor on the reference machine, and frame-players and frame-beam-night, which still read whole visits. Result on the reference machine at 6ad2725e: frame-eyes settled gpu.p99 8575 us (was 7807), frame.p99 3839 us (was 1423), system.max 2705 us (was 1280); frame-walk and the beam runs measured (Evidence). Gap left: no anchor pinned, as the world part of the scenarios fails on main; the walk and beam runs have no whole-visit anchor to set beside.
- [ ] backlog: a local software-rendered settled frame run gave no figures on a loaded host; the reference machine is the only place they come from.

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 frame-eyes, frame-walk and the beam runs settle (flag-driven `--settle` for client and seats); tests, check and analysis pass; the measured anchor awaits the reference machine
- 2026-12-16 measured scenarios and the walk and beam runs at 6ad2725e on the reference machine; the pin is refused because main's world part is over its budgets
- 2026-12-16 review fix: frame-eyes' report records its settled leg, so comparisons and anchors never mix it with whole-visit runs; the unit record corrected; the learning update is carried on main
