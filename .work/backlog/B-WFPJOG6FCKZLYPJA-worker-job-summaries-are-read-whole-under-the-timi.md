---
created: 2026-12-14
---

# B-WFPJOG6FCKZLYPJA Worker job summaries are read whole, under the timing gate

## Why
`Pool::timing_gate` exists so a finished job is read in every worker histogram or in none (L-H546MQYPGIWTA3RB), but the profile written on F9 or a failed visit and the timing lines of a window closed mid-session read those histograms one by one outside it, while workers are still finishing jobs: the same split the gate was added to stop, on a second path (`PILLARS.md`: one way of doing one thing).

## Done-when
- `Timings::write_summaries` and `Timings::summary` take the five worker summaries (`worker-job`, `worker-latency`, `mesh-job`, `column-job`, `light-job`) from one snapshot taken under `Pool::timing_gate`'s exclusive side.
- Production code no longer reads the workers' histograms through `Pool::jobs` outside the gate; `Timings::begin_frame` keeps its lock-free access to the running totals.
- A unit test with workers finishing jobs concurrently asserts `worker-job` equals `worker-latency` and `mesh-job + column-job + light-job` is at most `worker-job` in every `write_summaries` output, and fails against the ungated read.

## Notes
- Overarching review 47, finding 1. Ungated readers: `capi/src/timings.rs#Timings::summary`, `#Timings::locate`, `#Timings::write_summaries`, through `core/src/workers.rs#Pool::jobs`; callers `capi/src/profile.rs` (profile on F9 and on failed-visit quit) and `client/src/report.c#report_timings` via `mork_core_timing_line` (`report_window`, a measured window closed mid-session).
- `count(&pool.counters, …)` in `core/src/workers.rs` runs after `record_job_timings` and outside the gate, so `Pool::stats` can lag `Pool::timings` by one in-flight completion; decide whether the counters join the snapshot.
- Gated already: `Pool::timings`, `Pool::clear_timings` (`7b6ca3b1`, `task/worker-cpu-read`).
