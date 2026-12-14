---
phase: finalize
parent: U-MTZREF7D7WPMUOWO
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - scenario-world records MorkBuildCounts and Builds bytes per tick for two players building under rtt-100, and its verdict rejects a run with no predicted build in the timed window
  - A frame run (frame-eyes' builder, or frame-walk given the builder's script) records frame time with overlay jobs charged while building under rtt-100
  - Each is runnable from one commit on the measuring host through the harness run table, with the exact commands in STATE
---

# task/predict-build-measure

## Purpose
Make predict-build's step 4 measurable: the measured runs on the reference machine record, from one commit under rtt-100 with two players building, MorkBuildCounts, Builds bytes per tick, tick time and frame time with overlay jobs charged, and reject a run with no predicted build in its timed window.

## Scope
In:
- Server-side `Builds` datagram count and wire-byte counters (`server/src/stats.rs`, `server/src/sim.rs`).
- Two-player `rtt-100` predicted-build phase (`predict_build`) in `server/tests/world.rs#scenario::world` recording `MorkBuildCounts` and `Builds` bytes per tick, with verdict rejection on zero predicted builds in the timed window (`server/tests/world.rs`, `tools/harness/src/scenarios/mod.rs`).
- `frame-build` run in the harness run table (`tools/harness/src/runs.rs`), `scripts/bundle-run.sh`, `scripts/env.sh`, `scripts/frames.sh`, and `scripts/frame-players.sh`: `frame-eyes`' builder under `rtt-100` over a whole visit (per `L-IB7KYENKBAM3YMSW`), charging overlay jobs in `worker-job`/`mesh-job`/`pump`/`frame`, with `frames_build_gates` rejecting zero predicted builds or zero overlay jobs.
- Agreement test (`capi/src/walk_report.rs#builds_report_line_satisfies_frames_build_gates`) and `PILLARS.md` update.
- Local unmeasured proof of both runs and zero-build rejection; exact measured commands recorded here.

Out:
- Taking measured runs on the reference machine or measuring host (the lead runs these from one commit).
- New budgets in `trials.json` or changes to existing clean-link baselines (`frame-eyes`, `frame-walk`).

## Context & constraints
- `tools/harness/src/runs.rs` is the single source of truth for named runs (`bundle-run.sh`, `budget.sh`, `deploy.sh`).
- `L-IB7KYENKBAM3YMSW`: a measured window cannot open while players build in view, so `frame-build` reads the whole standing visit (`600` ticks, unsynced), matching `frame-eyes` and `frame-walk`.
- `D-RD4M4XKIL3AKTVZI` / `D-RU5OXNOXJ2EKDEIZ`: every measured run records machine, load, and code via `harness stamp` and runs through `mise run deploy <unit> <run>` on the reference machine; never name hosts here.
- No wall-time assertions; no new entries in `server/tests/servers.txt` (`world::scenario::world`'s reason updated).

## Next
Run the two measured commands below from one commit on the reference machine, then hand the measured build to the owner for play (slice/predict-build PLAN step 4).

### Measured commands (from one commit)
```bash
mise run deploy predict-build scenario-world
mise run deploy predict-build frame-build
```

## Evidence
- **What was already there vs added**:
  - `scenario-world`: already ran clean crowd/viewer, clean/lossy roof, and checkpoint phases, and `tools/harness/src/scenarios/mod.rs#world_figures` already rejected `check failed:` lines. Lacked a two-player `rtt-100` predicted-build phase, `ServerStats` counters for `Builds` datagrams/bytes, `MorkBuildCounts`/`Builds` bytes-per-tick figures, and zero-predicted-build rejection. Added `builds_datagrams_sent`/`builds_bytes_sent` (`server/src/stats.rs`, `server/src/sim.rs`), `scenario::predict_build` + `check_predict_build_window` (per-seat `judged_landed`, `overlay_jobs`, `outcomes_landed` plus server `edits_applied` and `builds_bytes`, `server/tests/world.rs`), and defense-in-depth `predict_build.judged_landed` presence/>0 rejection in `tools/harness/src/scenarios/mod.rs#world_figures`.
  - Frame run with builder: `frame-eyes` already ran the 8-player roof builder whole-visit and printed `builds predicted:` via `mork_core_builds_report` (`client/src/window_main.c`, `scripts/frames.sh#frames_judge`), and `core/src/workers.rs` already charged `JobKind::Overlay` to `worker-job` (`MorkTiming::WorkerJob`) and shown-sourced remeshes to `mesh-job`. Lacked `rtt-100` impairment on server/client, `timing worker-job [` in `frames_reported_on_work`, a run-table entry for the impaired builder, and a gate rejecting zero predicted builds, landed outcomes, or overlay jobs. Added `frame-build` to `tools/harness/src/runs.rs`, `scripts/bundle-run.sh`, `scripts/frame-players.sh` (`frames_build_gates`, `rtt-100` seeds 1/2/3..9), `server_extra_args` / `frames_server_args` in `scripts/env.sh` and `scripts/frames.sh`, and `capi/src/walk_report.rs#builds_report_line_satisfies_frames_build_gates`.
- **Local unmeasured runs (build host)**:
  - `MORK_SOFTWARE_RENDER=1 mise x -- scripts/frame-players.sh build` (46 s, exit 0): `round trip 104 ms`, `builds predicted: sent 45, judged 22 landed / 0 denied / 23 unjudged, outcomes 41 landed / 4 denied / 0 unstored / 0 dropped / 0 refused, rollbacks 0, mispredicted 0, missed 0, overlays 44, remeshes 378, slots peak 2, waits 11 (total 2044220 us, max 317108 us)`, server `applied 83 breaks 106 placings`, `outcomes 744 datagrams 8472 bytes`, `timing worker-job` 31666 counted, `timing mesh-job` 15543 counted, `timing frame` 412 counted; passed `frames_build_gates`.
  - `scripts/world.sh --ignored --exact scenario::world` on `base` content (`MORK_CONTENT=$(content_dir base)`, 223.82 s test, exit 3 void on build host CPU load 33.2 %, test itself `ok`): `predict_build` 150 ticks (4.97 s, `tick.cpu.p95 88 us`, `missed_ticks 0`), `seat 0: sent 17, judged 16 landed / 1 unjudged, outcomes 16 landed, overlays 17, remeshes 421`, `seat 1: sent 17, judged 17 landed, outcomes 16 landed, overlays 17, remeshes 306`, `the wire carried 1419 Builds bytes in 129 datagrams over 150 ticks (33 server edits)`, `predict_build.builds_datagrams 129 datagrams`, `predict_build.builds_bytes_per_tick 9.46 bytes/tick`, zero failed checks.
  - Zero-build rejection proven: observed live on an earlier sloped-spawn setup (`check failed: predict_build: seat 0 predicted no build in the timed window (sent 0)`), and pinned by unit tests `server/tests/world.rs#scenario::predict_build_window_rejects_a_run_with_no_predicted_build` (per-seat zero `judged_landed`, `overlay_jobs`, `outcomes_landed`, and server zero `edits_applied`, `builds_bytes`), `tools/harness/src/scenarios/mod.rs#a_scenario_whose_checks_failed_or_whose_phase_gives_no_figure_breaks_the_instrument` (zero and omitted `predict_build.judged_landed`), and `capi/src/walk_report.rs#builds_report_line_satisfies_frames_build_gates` (zero `judged_landed`, `outcomes_landed`, `overlay_jobs`).
- **Verification**:
  - `mise x -- mise run check`: 14 s of 60 s budget (exit 0).
  - `mise x -- mise run analysis`: 30 s of 60 s budget (exit 0).
  - `mise x -- mise run test`: 157 s of 151 s budget unmeasured on loaded build host (exit 0; 1212 Rust tests, `server/tests/servers.txt` unchanged at 51 server tests).
  - `dev-proc check`: exit 0.
- Integration (lead): carbon review fix first (3 Must), verify merge with no findings; CI 49333194145 green (check 20 s, analysis 18 s, suite 109 s); measured suite on 841c6f55 119 s of 151 s (others 2.3 % / 2.9 %); merged tree check 6 s, analysis 10 s, suite 95 s, dev-proc check ok

## Harvest
- [x] perf: measurement-harness work only — added two `Relaxed` atomic increments in `server/src/sim.rs#tell` when a `Builds` datagram is queued (zero allocations, zero hot-path overhead when idle) and added the `rtt-100` predicted-build phase to `scenario-world` plus `frame-build` to the harness run table; measured runs on the reference machine remain for the lead to take from one commit, no performance gaps left.
- [x] process: `slice/harness-process` (S5/S7) handoff, carried into its `PLAN.md` S5 and S7:
  - S5 (`scripts/frames.sh` judgement into the harness): preserve `timing worker-job [` in `frames_reported_on_work` (added here so `frame-build` and other work runs report worker-job timings).
  - S7 (`scripts/frames.sh` runner and `scripts/frame-players.sh` into the harness): carry server extra arguments (`server_extra_args` / `frames_server_args`, used for `--link-latency-ms`/`--link-loss-permille`/`--link-seed`) into the harness server launcher; add `frame-build` as the 11th `frame-players` run with `frames_build_gates` (checking `judged landed >= 1`, `outcomes landed >= 1`, `overlays >= 1`); and repoint `capi/src/walk_report.rs#builds_report_line_satisfies_frames_build_gates` and its `PILLARS.md` Agreements row alongside `walk_report_text_satisfies_frames_walk_gates`.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 added Builds byte counters, scenario-world rtt-100 predict_build phase, and frame-build run; proved unmeasured locally
- 2026-12-14 rebased onto main (S1) and addressed review findings (Must 1–3, Should 4–7, Nits 8–10); re-proved scenario::world on base content and frame-players.sh build locally
- 2026-12-14 phase execute → finalize
