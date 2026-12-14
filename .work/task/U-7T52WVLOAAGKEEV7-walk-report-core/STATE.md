---
phase: execute
parent: U-MTZREF7D7WPMUOWO
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - The build counts' rollup (unjudged, denied, heard, mispredicted) is done once, in the core behind the C API or in one C helper guarded by a `static_assert` on `sizeof(MorkBuildCounts)`; `client/src/walk_report.c` and `client/src/window_main.c` no longer each sum the fields, and `MorkBuildCounts::outcomes_heard` saturates.
  - A suite test holds `walk_report_builds_text` against `scripts/frames.sh`'s `builds predicted:` match, with its own `PILLARS.md` Agreements row.
  - '`report_window`''s build line covers what its doc comment says: either the measured window only, or the comment names it visit-wide beside `report_queue`.'
  - The walk report's moving-phase counts come from `MorkPredictionCounts::since` in the core (the report observed and formatted behind the C API, as `mork_core_timing_line` does), or, failing that, `client/src/walk_report.c` holds a `static_assert` on `sizeof(MorkPredictionCounts)` so a new counter fails the C build.
  - A suite test runs `frames_walk_gates` (`scripts/frame-players.sh`) against text from `walk_report_text` and fails when either side's wording moves.
  - '`PILLARS.md`''s Agreements table has a row for `client/src/walk_report.c` ↔ `scripts/frame-players.sh#frames_walk_gates` naming that test.'
---

# task/walk-report-core

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-X2VESL2KXKIBHGN4 The walk report's counts come from the core, and its text agrees with the frame-walk gates by test

### Why
The C client re-derives prediction counts the core already derives (D-EXHBTKQYWWCHTYMC, D-GFA2WEPZTFD5MWA7), so a counter added to `MorkPredictionCounts` in Rust compiles in C unchanged and the walk report silently prints visit totals as moving-phase deltas; and the `frame-walk` gates parse that report's text with no test holding the two together, so a reworded line breaks a measured run on the reference machine instead of the suite (`PILLARS.md`: where two files must agree, a test says so).

### Done-when
- The walk report's moving-phase counts come from `MorkPredictionCounts::since` in the core (the report observed and formatted behind the C API, as `mork_core_timing_line` does), or, failing that, `client/src/walk_report.c` holds a `static_assert` on `sizeof(MorkPredictionCounts)` so a new counter fails the C build.
- A suite test runs `frames_walk_gates` (`scripts/frame-players.sh`) against text from `walk_report_text` and fails when either side's wording moves.
- `PILLARS.md`'s Agreements table has a row for `client/src/walk_report.c` ↔ `scripts/frame-players.sh#frames_walk_gates` naming that test.

### Notes
- Overarching review 47, finding 2. Duplicated in `client/src/walk_report.c`: `counted_since` (19 hand-subtracted fields; Rust's `core/src/predict.rs#MorkPredictionCounts::since` also zeroes `distance_max` when no correction happened), `metres_between` and `moves` (`core/src/predict/evidence.rs`'s distance and horizontal moving speed).
- `frame-walk` runs only through `mise run deploy`, so today nothing in the suite exercises the gates' regexes.
- Added by `869b72c0` (`slice/predict-walk` task 3).
- Overarching review 51, finding 1: widen to cover the sibling MorkBuildCounts rollup and report line — deduplicate the hand-summed add_sat rollup in client/src/walk_report.c and client/src/window_main.c (moving rollup/formatting into the core behind the C API, or sharing one C helper guarded by static_assert on sizeof(MorkBuildCounts)), make core/src/predict/builds.rs#MorkBuildCounts::outcomes_heard saturating, add a suite test and PILLARS.md Agreements row for walk_report_builds_text against scripts/frames.sh's 'builds predicted:' match (and slice/predict-build step 4's frame-eyes gate), and resolve window_main.c#report_window printing visit-wide build counts against its doc comment (either clear prediction counts on measure_frame_begin or gate Predictor::clear_counts/Replica::clear_shown_peaks to test/input builds and document 'builds predicted' beside report_queue reading &app.walk_report.last.builds).


## Next
Neon codes it on its branch, then carbon reviews.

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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
