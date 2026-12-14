---
created: 2026-12-14
---

# B-X2VESL2KXKIBHGN4 The walk report's counts come from the core, and its text agrees with the frame-walk gates by test

## Why
The C client re-derives prediction counts the core already derives (D-EXHBTKQYWWCHTYMC, D-GFA2WEPZTFD5MWA7), so a counter added to `MorkPredictionCounts` in Rust compiles in C unchanged and the walk report silently prints visit totals as moving-phase deltas; and the `frame-walk` gates parse that report's text with no test holding the two together, so a reworded line breaks a measured run on the reference machine instead of the suite (`PILLARS.md`: where two files must agree, a test says so).

## Done-when
- The walk report's moving-phase counts come from `MorkPredictionCounts::since` in the core (the report observed and formatted behind the C API, as `mork_core_timing_line` does), or, failing that, `client/src/walk_report.c` holds a `static_assert` on `sizeof(MorkPredictionCounts)` so a new counter fails the C build.
- A suite test runs `frames_walk_gates` (`scripts/frame-players.sh`) against text from `walk_report_text` and fails when either side's wording moves.
- `PILLARS.md`'s Agreements table has a row for `client/src/walk_report.c` ↔ `scripts/frame-players.sh#frames_walk_gates` naming that test.

## Notes
- Overarching review 47, finding 2. Duplicated in `client/src/walk_report.c`: `counted_since` (19 hand-subtracted fields; Rust's `core/src/predict.rs#MorkPredictionCounts::since` also zeroes `distance_max` when no correction happened), `metres_between` and `moves` (`core/src/predict/evidence.rs`'s distance and horizontal moving speed).
- `frame-walk` runs only through `mise run deploy`, so today nothing in the suite exercises the gates' regexes.
- Added by `869b72c0` (`slice/predict-walk` task 3).
