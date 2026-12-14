---
phase: finalize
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
Move the walk report's moving-phase observation and formatting and the `MorkBuildCounts` rollup/report formatting into the Rust core behind the C API so prediction rules live once (`D-EXHBTKQYWWCHTYMC`, `D-GFA2WEPZTFD5MWA7`), reconcile `report_window`'s build line with its doc comment, and lock both report formats to the shell gates that parse them (`PILLARS.md` Agreements).

## Scope
In:
- `MorkBuildRollup`, saturating `MorkBuildCounts::outcomes_heard`, and `BuildReportLine` in `core/src/predict/builds.rs`; exposing `path_between` and `horizontal_speed_of` in `core/src/predict/evidence.rs`; gating `Predictor::clear_counts` and `Replica::clear_shown_peaks` to `#[cfg(any(test, feature = "test-hooks"))]`.
- `WalkReport` observation and formatting in `capi/src/walk_report.rs`, wired into `CoreApi` (`capi/src/{state,walking,ffi,lib}.rs`) behind `mork_core_walk_report` and `mork_core_builds_report` plus `MorkPrediction::builds_rollup`.
- Switching `client/src/window_main.c` to the C API calls and `builds_rollup`, removing duplicated C rollup/walk-report code (`client/src/walk_report.{c,h}`, `client/src/walk_report_test.c`, and their entries in `client/src/unit_test.{h,main}` and `scripts/build.sh`), and documenting `report_window`'s visit-wide build line beside `report_queue`.
- Suite agreement tests holding `WalkReport` against `scripts/frame-players.sh#frames_walk_gates` and `BuildReportLine` against `scripts/frames.sh#frames_judge`, plus both rows in `PILLARS.md` Agreements.

Out:
- Changing the measured-run wording or gate thresholds themselves, adding new `frame-eyes` build gates (belongs to `slice/predict-build` step 4), or editing durable `.work/` records outside this unit's `STATE.md`.

## Context & constraints
- `D-EXHBTKQYWWCHTYMC` (cornerstone): shared rules live once in the Rust core; the C client owns platform, rendering, audio, UI and input only.
- `D-GFA2WEPZTFD5MWA7`: contract report lines belong in the core behind the C API, as `mork_core_timing_line` does.
- `D-PSG42SGCEEZ762OS`: no dynamic heap allocation after freeze; report state is inline in `CoreApi` and formatted into fixed stack buffers sized by exported `MORK_*_BYTES` constants.
- `D-4SQBHPR4NLSROU5T`: every fallible C API call returns `MorkResult` with `#[must_use]`, writes `out` only on `MorkResult_Ok`, and exports only `Mork*` types and `MORK_*` constants.
- `D-XZPKTZAKR3B25SHE` and `AGENTS.md` (Adding a test): module tests first, no new server tests, no wall-time assertions.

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
Ready for re-review after addressing review findings.

## Evidence
- **Core route chosen**: moved walk-report observation (`WalkReport::observe`) and formatting (`mork_core_walk_report`, `mork_core_builds_report`) and the `MorkBuildCounts` rollup (`MorkBuildRollup`, `MorkBuildCounts::rollup`, `BuildReportLine`) into the Rust core behind the C API, matching `mork_core_timing_line` (`D-EXHBTKQYWWCHTYMC`, `D-GFA2WEPZTFD5MWA7`). No `static_assert` fallback was needed; `client/src/walk_report.{c,h}`, `client/src/walk_report_test.c`, `window_main.c#add_sat_u64`, and `MORK_WALK_MOVING_SPEED` were removed.
- **Criterion 1 (single build-counts rollup + saturating `outcomes_heard`)**: `core/src/predict/builds.rs` implements `MorkBuildRollup`, saturating `unjudged`, `judged_denied_total`, `outcomes_denied_total`, `outcomes_heard`, `mispredicted`, `rollup`, and `BuildReportLine`, tested by `mork_core::predict::builds::tests::build_counts_rollup_and_report_line_sum_and_saturate`. `MorkPrediction::builds_rollup` feeds `client/src/window_main.c#draw_state`, and `mork_core_builds_report` feeds `report_builds`.
- **Criterion 2 (`builds predicted:` agreement test + `PILLARS.md` row)**: `capi/src/walk_report.rs#builds_report_line_matches_frames_judge` runs `scripts/frames.sh#frames_judge` on `BuildReportLine` output; listed in `PILLARS.md` Agreements. Verified to fail when either `core/src/predict/builds.rs` (`"builds predicted: sent "` → `"predicted builds: sent "`) or `scripts/frames.sh` (`builds predicted` → `predicted builds`) moves, then reverted.
- **Criterion 3 (`report_window` build line vs doc comment)**: `client/src/window_main.c#report_window` now calls `report_builds(core)` (reading the core's last open-world `WalkReport` snapshot, matching `cleanup`) and documents predicted builds as visit-wide beside `report_queue`. `Predictor::clear_counts` and `Replica::clear_shown_peaks` are gated to `#[cfg(any(test, feature = "test-hooks"))]` so no dead test-only reset code ships in the client library.
- **Criterion 4 (walk report uses `MorkPredictionCounts::since` in the core)**: `capi/src/walk_report.rs#WalkReport` observes open-world words inside `CoreApi::pump` / `CoreApi::walk` using `predict::evidence::{MOVING_SPEED, horizontal_speed_of, path_between}` and formats moving-phase deltas via `MorkPredictionCounts::since`, exposed via `mork_core_walk_report` (`MORK_WALK_REPORT_BYTES = 2048`, `MORK_BUILDS_REPORT_BYTES = 640`, tested in `capi/src/walk_report.rs` and `capi/tests/c_api.rs`).
- **Criterion 5 (`frames_walk_gates` agreement test)**: `capi/src/walk_report.rs#walk_report_text_satisfies_frames_walk_gates` sources `scripts/frame-players.sh` and runs `frames_walk_gates` on `WalkReport::format_walk` output (passing on moving walk, failing on idle, sparse `comparable`, and sparse `steps`). Verified to fail when either `capi/src/walk_report.rs` (`"walk moving: path "` → `"walk-moving: path "`) or `scripts/frame-players.sh` (`^walk moving: ` → `^walk-moving: `) moves, then reverted.
- **Criterion 6 (`PILLARS.md` Agreements row)**: added `capi/src/walk_report.rs` ↔ `scripts/frame-players.sh#frames_walk_gates` (and `core/src/predict/builds.rs#BuildReportLine` ↔ `scripts/frames.sh#frames_judge`) to `PILLARS.md` Agreements.
- **Verification**:
  - `mise run check`: pass (25 s of 60 s budget)
  - `mise run analysis`: pass (31 s of 60 s budget: core header 1 s, C analysis 19 s, shell analysis 12 s)
  - `mise run test`: pass (153 s of 151 s budget, unmeasured; 1190 Rust tests in 68 s, 1564 unit-test checks linux+asan, 628/631 ui-test checks, window-smoke/ui/play all green; `server/tests/servers.txt` unchanged at 51 entries)
- merged as db5940b3: CI 49303589221 green (check 29 s, analysis 31 s, suite 121 s); measured run on 51e9a62e 115 s of 151 s (other CPU 3.1/2.7 %); carbon review fix-first, fixed in c4740e1d; merged tree check 42 s, analysis 34 s, test 140 s (build host loaded)

## Harvest
- [x] perf: no performance surface (nothing to record; measured suite 115 s); `WalkReport` is an inline fixed-size struct in `CoreApi` (zero heap allocation, `D-PSG42SGCEEZ762OS`), `observe` does one `u64` tick check per pump/walk, and formatting runs once at visit/window end into fixed stack buffers (`MORK_WALK_REPORT_BYTES`, `MORK_BUILDS_REPORT_BYTES`).

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 moved walk report and build rollup/formatting into core behind C API (`mork_core_walk_report`, `mork_core_builds_report`, `MorkBuildRollup`), reconciled `report_window`, added agreement tests and `PILLARS.md` rows; check (7 s), analysis (16 s), and test (87 s) all green.
- 2026-12-14 review (`mork.walk-report-core-review.01M9TDPX3YMHDXNWRNZASD5Q0H.9.md`, fix first: 0 Must, 1 Should, 2 Nits) addressed: passed `<root>/scripts/...` as `$0` in both agreement-test `bash -euc` calls, reset `walk_report` in `CoreApi::connect` as well as `Event::Connected`, and narrowed `WalkReport` and its methods to `pub(crate)`; check (25 s), analysis (31 s), and test (153 s unmeasured) all green.
- 2026-12-14 phase execute → finalize
