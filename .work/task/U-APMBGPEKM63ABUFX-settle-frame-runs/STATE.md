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
Held for the reference machine: take one `scenarios` deploy of this change there (frame-eyes is the scenarios part; frame-walk and the beam runs are measured by `harness run` on it), judge it, and have the lead or the owner pin it as the new anchor (`scripts/scenarios-store.sh pin <id>`). Fill the new figures into Evidence beside the old ones; the old figures are the anchor's.

## Evidence
- Code: frame-eyes, frame-walk, frame-beam, -beam-glow, -beam-near, -beam-glow-near, -beams and -beams-coarse have `settle: true` in `tools/harness/src/run/frame_run.rs`; the harness passes `--settle` to the windowed client and to every seat from that flag (frame-build's per-argument `--settle` dropped for it), and the judge wants only `mesh-job` and `worker-job` (`ui-script` runs before the settle). frame-players and frame-beam-night stay whole-visit.
- Comparison: the report's stamp entry for frame-eyes records `leg: settled` (`Part::leg`), which is part of the setup runs are compared across, so whole-visit entries stay out of the settled run's baseline and anchor and the new anchor stays eligible (`a_run_is_compared_only_with_runs_of_its_own_leg`).
- Harness unit tests 198 pass (definition table, client and seat arguments, guards, the leg); `mise run check` 13 s of 60 s, `mise run analysis` 25 s of 60 s, `mise run test` 125 s of 151 s (warm build; the first try hit the 10 min limit in builds on a heavily loaded host).
- Old figures (anchor run 20261215T220120Z-scenarios, e7f5c39498, whole visit, frame-eyes): gpu.p99 7807 us, frame.p99 1423 us, system.max 1280 us, actors.gpu-share 1852 us, resident 144543744 bytes; connect-to-near-meshed 6235 ms, connect-to-playable 16465 ms. frame-walk and the beam runs have no anchored figures.
- New figures: none yet. Local software-rendered runs of frame-eyes, frame-walk and frame-beams failed with a timeout (frames of 0.5 s on a heavily loaded host); the unchanged frame-players failed there too, so the settled path is not shown end to end locally. The budgets in trials.json are absolute and unchanged; they are not re-set without a measured run.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: frame-players and frame-beam-night still read whole visits; the move-once ruling named frame-eyes, frame-walk and the beam runs, and frame-beam-night (a glow-set viewpoint run with one idle seat, no builders) was read as outside it. The owner says whether it moves too.
- [ ] perf: frame-eyes, frame-walk and the beam runs now read counts and timings over the settled leg (`--settle` on the windowed client and every seat), so their figures measure the scene and not the join; the scenarios comparison keeps settled and whole-visit runs apart. Not done: the measured re-anchor on the reference machine, and frame-players and frame-beam-night, which still read whole visits. Gap left: no figure of the settled frame-eyes, frame-walk or beam runs exists yet, so the old frame-eyes figures (gpu.p99 7807 us, frame.p99 1423 us) have no new ones beside them.
- [ ] backlog: a local software-rendered settled frame run gave no figures on a loaded host; the reference machine is the only place they come from.

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 frame-eyes, frame-walk and the beam runs settle (flag-driven `--settle` for client and seats); tests, check and analysis pass; the measured anchor awaits the reference machine
- 2026-12-16 review fix: frame-eyes' report records its settled leg, so comparisons and anchors never mix it with whole-visit runs; the unit record corrected; the learning update is carried on main
