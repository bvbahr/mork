---
created: 2026-12-14
---

# B-C2IJOED4D23UBM3S Make the core's report rollups and lines exhaustive over their counters

## Why
Moving the walk and predicted-build report rollups and lines into Rust was meant to make adding a counter to `MorkBuildCounts` or `MorkPredictionCounts` a compile error unless the rollups and formatters account for it, and to keep the C API and C report layer consistent. Currently the rollups and formatters project individual fields instead of destructuring, leaving the silent counter-omission hazard open, and small inconsistencies remain along the `core` -> `capi` -> `client` report path.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
From Overarching review 52, Finding 2 (`.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-14g.md`):
- Destructure `MorkBuildCounts` in `unjudged`, `outcomes_heard` and `BuildReportLine::fmt` (`core/src/predict/builds.rs`), and `MorkPredictionCounts` in `WalkReport::write_counts` (`capi/src/walk_report.rs`), so adding a counter fails to compile until accounted for.
- Export `MorkPredictionCounts::NONE` (and `MorkBuildRollup::NONE`) to collapse `WalkReport::new`'s hand-repeated zeroed fields (`capi/src/walk_report.rs`).
- Reject a null `out` up front in both `mork_core_walk_report` and `mork_core_builds_report` before entering the core and formatting onto the stack (`capi/src/ffi.rs`).
- Rename `write_path` in `capi/src/ffi.rs` (e.g. `write_cstr`) to match its multi-line report callers.
- Move `BuildReportLine`'s cbindgen exclusion from an inline `/// cbindgen:ignore` to `capi/cbindgen.toml`'s `[export] exclude` (if kept `pub`).
- Update `client/src/report.h`'s stale format list (including `scripts/frame.sh` -> `scripts/frames.sh`) and decide whether `report_walk` and `report_builds` belong beside `report_timings` in `client/src/report.{h,c}` rather than as `static` helpers in `client/src/window_main.c`.
