---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - The cause is named in DESIGN.md with evidence from the code and a reproduction
  - A test written first, seen to fail on main, shows the own view's height over a walked step never moves back toward the lower step during the ease (under prediction and its reconciliation)
  - The fix makes that test pass; check, analysis and timeout 10m mise run test pass on the branch tip
  - The owner judges the step ease smooth in single-player
---

# task/step-ease-snap

## Purpose
The owner's playtest of main in single-player (2026-12-15): walking up a step, the view's ease does not ease: it rises, jumps back for one frame to almost the start, then back to the higher step. Find why and make the step ease smooth (D-BWD3ZZNLOFHRNKOO)

## Scope
In: the core writes the own step lag into the view whenever it shows the own pose (`capi/src/state.rs` `show`), the test written first that proves it, and the pump copy's comment.
Out: the ease's curve and its time (D-BWD3ZZNLOFHRNKOO, content's `remote_easing.step_ms`); the other actors' blend; aim against the lagged crosshair (B-F72HWL3DLI2HOHJE); the C client.

## Context & constraints
- Cause and evidence are in DESIGN.md. The regression came with predict-walk (8ebd791d): the walk's prediction, and the pump's word after the lag is copied, show the pose after the view's lag was taken.
- The window's frame order (pump, walk, camera, actors' pump) must stay. The actors' pump draws at the lag and then decays it. The camera reads the view's lag before that pump runs.
- The own view rises over step_ms, eased out, and a teleport ends the lag (D-BWD3ZZNLOFHRNKOO). The fix keeps both.


## Next
Close: every criterion holds and the harvest is recorded.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Failing first, on main's code: `cargo test -p mork-capi --lib the_eye_rises_up_a_step` fails at the frame that shows the climb. The eye's height above the lower step, frame by frame:
  - heard: `[0.0, 0.0, 0.25, 0.0399, 0.0764, 0.109, 0.139, 0.165, 0.1875, …, 0.25]`
  - walked, alone: `[0.0, 0.25, 0.0399, 0.0764, …, 0.25]`
- Cause confirmed by a local trial that was not committed: the one line in `show` (DESIGN.md) makes both cases ease (`[0,0,0,0.0399,…]` and `[0,0,0.0399,…]`), and all 76 capi lib tests pass. clippy (`-D warnings`) and fmt are clean on the test.
- With the fix (`show` writes the view's lag with the pose), `the_eye_rises_up_a_step_without_dropping_back` passes; the eye's height above the lower step, frame by frame, never falls:
  - heard: `[0, 0, 0, 0.0399, 0.0764, 0.1094, 0.1389, 0.1649, 0.1875, 0.2066, 0.2222, 0.2344, 0.2431, 0.2483, 0.25, …, 0.25]`
  - walked: `[0, 0, 0.0399, 0.0764, 0.1094, 0.1389, 0.1649, 0.1875, 0.2066, 0.2222, 0.2344, 0.2431, 0.2483, 0.25, …, 0.25]`
- `mise run check` passes in 35 s wall (its own 16 s). `mise run analysis` passes in 10 s. `timeout 10m mise run test` passes in 181 s wall (suite 89 s, 1260 nextest tests; unmeasured, not a judged run).
- `dev-proc check` exits 0; its one warning is the zombie slice's non-empty Next, outside this unit.
- Merged on main as 20283ba8 (code identical to the tested tip: main differed only in .work); on main: check ok, analysis ok, the test passes; branch tip: check 35 s, analysis 10 s, suite 89 s of 151, 1260 tests.
- Criterion 4: the owner judged the step ease smooth in single-player (owner, 2026-12-15, sheet 2026-12-15-owner-gates, step-ease-feel = smooth).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: the view is a snapshot the window reads after the walk. Whatever writes the own pose into it (`show`) writes everything the camera combines with that pose in the same place. Splitting the two across the pump and the walk is what made the eye jump a step. → L-GRIFJAOWNJNE4WLL
- [x] process: the step ease's tests (remotes, state) checked the lag the actors hold, never the lag the camera reads. A test of a value the client combines should read the view as the window reads it, frame by frame. → kept as the cue of L-GRIFJAOWNJNE4WLL, where a test author finds it; no process change beyond it

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
- 2026-12-15 fixed: `show` writes the own step lag with the pose; the test passes; check, analysis, suite and dev-proc check pass
- 2026-12-15 diagnosed: the view's step lag is copied before show writes the predicted pose; the failing test is committed, and the fix is specified in DESIGN.md
- 2026-12-15 owner (sheet 2026-12-15-owner-gates, step-ease-feel): smooth; criterion 4 holds
- 2026-12-15 phase execute → finalize
