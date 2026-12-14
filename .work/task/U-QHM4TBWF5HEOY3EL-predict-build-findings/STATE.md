---
phase: finalize
parent: U-MTZREF7D7WPMUOWO
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - scenario-world's walk.network.live_bytes_growth reads, its cause explained, and the network group's live bytes judged without a refused figure or a hidden shrink
  - the builds report line names each unjudged build's cause, so a run says why a build went unjudged
  - frame-build's unjudged builds and shown-slot waits are explained from the run's logs or a local repro, with a proposed fix the lead can put to review
---

# task/predict-build-findings

## Purpose
Step 4's measured runs on the reference machine (af39b39c) showed two things to settle before the owner plays predicted builds: scenario-world exited 1 because its figure reader refuses walk.network.live_bytes_growth -2394 bytes (0 in every earlier run), and frame-build's builder left 20 of 45 builds unjudged and waited up to 2.25 s (10 waits, 7.2 s in all) for a shown slot.

## Scope
In: root-cause and fix `scenario-world`'s `walk.network.live_bytes_growth -2394 bytes` refusal; expose per-cause unjudged counts on the `builds predicted:` report line (`core/src/predict/builds.rs#BuildReportLine`, `capi/src/walk_report.rs#MORK_BUILDS_REPORT_BYTES`, `mork_core_builds_report`) while keeping `scripts/frame-players.sh#frames_build_gates` and its agreement test in step; explain `frame-build`'s 20 unjudged builds, 2.25 s shown-slot waits, server `Unseen 12` and 7 lost sessions, and propose a fix for the waits and unjudged builds.
Out: changing the shown-slot two-slot design; implementing the worker-queue / mesh-list priority fix (proposed below for review); re-running measured scenarios on the reference machine.

## Context & constraints
Parent slice: `.work/slice/U-MTZREF7D7WPMUOWO-predict-build/` (`STATE.md`, `DESIGN.md`). Measured logs from the reference machine at `af39b39c` are in `/scratch/agent1/mork/U-QHM4TBWF5HEOY3EL/runs/` (`scenario-world/` and `frame-build/`). Historical runs on the reference machine are in `/opt/coding/share/mork/scenarios/runs` (read-only): 50 of 51 runs printed `walk.network.live_bytes_growth 0 bytes`, and the `af39b39c` run printed `-2394 bytes`. `D-NQZOY45L24TQMRQ7` settles that the network runtime's live bytes are a figure, not an assertion, because no event orders quinn's frees.

## Findings & proposal

### 1. `walk.network.live_bytes_growth -2394 bytes`
- **Cause**: `server/tests/world.rs#scenario::world` sampled `group_live_bytes(Group::Network)` once immediately after `crowd.build` returned (as soon as the sim applied the last build, while `server/src/session.rs#serve` on `Group::Network` was still flushing and freeing `Bytes::copy_from_slice` datagram buffers from `build`'s 2304 kbit/s burst) and once after `crowd.walk` (144 kbit/s steady). Catching ~2394 bytes of in-flight datagram `Bytes` at the `build` -> `walk` tick boundary made `after - before` negative (50 earlier runs happened to sample between ticks and read `0`).
- **Fix**:
  1. `server/tests/support/world.rs#WalkFloor` (used by `Crowd::walk`) samples `group_live_bytes(Group::Network)` over two short bookend windows (`WALK_FLOOR_TICKS = 30`): an opening window starting after `WALK_FLOOR_DRAIN_TICKS = BUILD_OUTCOME_REPEATS` ticks so `crowd.build`'s outcome repeats drain first, and a closing window at the end of `walk` (held non-overlapping over `SUITE.walk` by a `const` assert). If either window goes unsampled, `Crowd::walk` fails via `checks.check("walk", ...)` and returns `None` rather than fabricating `0`.
  2. `tools/harness/src/scenarios/mod.rs#world_figures` stays unchanged: every scenario figure remains `>= 0` (matching `store::worse`'s non-negative reference invariant and ensuring any genuine shrink still surfaces instead of passing silently).

### 2. `frame-build`: 20/45 unjudged builds, 2.25 s shown-slot waits, `Unseen 12`, and `lost 7`
- **Unjudged builds (20 of 45 on the reference machine; 15 of 45 in local build-host repro: `14 fallback / 0 unready / 1 crowded / 0 full-frame / 0 no-slot / 0 table-full`)**:
  - Nearly all unjudged builds are `Cause::Fallback`, matching `walk stationary: stalls 213, fallbacks 3 entered and 4 left` on the reference machine (213/522 = 41% of eligible ticks; 20/45 = 44% of builds) and `stalls 98, fallbacks 4 entered` locally.
  - Why walk stalls and enters fallback: `frame-build` starts building while all 14,157 chunks of the 16x6 view distance are still streaming and meshing (`connect-to-playable` 9.2 s, `connect-to-near-meshed` 12.1 s, `queue: at most 8976 out of 16384`, `worker-latency` p50 1.92 s / p99 2.75 s / max 2.82 s, `want pushbacks 1294`). `JobKind::Edit` jobs for the roof chunk under the player's feet sit at the back of the single FIFO `core/src/workers.rs#Pool::jobs`. With `QUEUED_EDITS = 4` (`core/src/replica.rs`), four builders on the same roof (~8–10 edits/s) overflow `1 + QUEUED_EDITS = 5` edits before a single `Edit` drains through the ~2 s FIFO backlog (and 2% `rtt-100` loss also triggers `needs_full`). The resulting `Want { full: true }` repair queues behind distant streaming wants on the control stream (`want pushbacks 1294`) and its `JobKind::Install` queues behind the same FIFO worker backlog, keeping `Entry::is_current() == false` (`Collision::Unready`) for seconds. Because the player stands on that chunk, walk replay stalls (`Why::Missing`) into fallback before the build is judged, classifying builds as `Cause::Fallback` (`0 unready`). The remaining `1 crowded` is expected from seat 7 (the nearest of the three headless builders, seats 5–7 at 6 m, 4 m, and 2 m away) under `rtt-100` staleness; `0 full-frame / 0 no-slot / 0 table-full`.
- **Shown-slot waits (`waits 10, total 7234587 us, max 2253854 us` on the reference machine; `waits 11, total 4125225 us, max 1021607 us` locally)**:
  - Not pool exhaustion (`slots peak 2` of 54 `predicted_slots`) and not a defect in the two-slot-per-chunk design.
  - `JobKind::Overlay` and shown-chunk/neighbour `MeshJob`s share the single FIFO `Pool::jobs` and round-robin `Tables::to_mesh`/`Tables::meshing` (drained at `pump.mesh_checks = 512` per pump across up to 14,157 chunks) with thousands of distant streaming jobs. While an `Overlay` sits `BuildingPhase::InFlight` (up to ~2.25 s on the reference machine, matching `worker-latency` p95 2.49 s / max 2.82 s) or both shown slots are pinned by queued neighbour `MeshJob`s, the next edit/build hits `Replica::start_wait` (`core/src/replica/shown.rs`) and waits for the FIFO backlog to drain.
- **Server `Unseen 12` and `sessions: started 8 clean 1 lost 7`**:
  - `lost 7` is ordinary by design (`scripts/frames.sh` lines 17–19): the 7 headless seats have no orderly stop and are stopped via `process_stop` after the windowed client disconnects cleanly (`clean 1`), so the server counts all 7 lost after `idle_timeout_ms` (same in historical `frame-eyes` runs).
  - `Floating 3 Unseen 12` is ordinary for four staggered builders 2 m apart on one roof under `rtt-100` (historical clean-link `frame-eyes` runs show `Floating 2 Unseen 10` and `Taken 48 Unseen 40`). The windowed client itself had `outcomes 42 landed / 3 denied` with `rollbacks 0, mispredicted 0` (all 3 denied builds were unjudged).
- **Proposal, reviewed and not taken for predict-build**: the design verdict found that frame-build builds from the first tick, during the join. So the next step is a frame-build run that waits until the view has settled. That run tells whether the waits and unjudged builds come only from the join. Priority for interactive work over streaming goes to the backlog item this task harvests, with the traps the review found.

## Next
Merged to main; harvest, then close. The frame-build run that waits for a settled view follows as a task under predict-build.

## Evidence
- Fail-first verification:
  - `server/tests/world.rs#walk_floor_tracks_bookend_windows_past_build_tail_and_spikes`: failed against the half-split accumulator (`left: Some(-2394), right: None` on drain-only sampling); passes after switching `WalkFloor` to bookend floor windows (`WALK_FLOOR_DRAIN_TICKS`, `WALK_FLOOR_TICKS`).
  - `core/src/predict/builds.rs#build_counts_rollup_and_report_line_sum_and_saturate`: failed before fix lacking `(0 fallback / 0 unready / 1 crowded / 0 full-frame / 0 no-slot / 0 table-full)`; passes after updating `BuildReportLine` and raising `MORK_BUILDS_REPORT_BYTES` to `1024` (`capi/src/walk_report.rs#worst_case_reports_fit_their_bounds`, `builds_report_line_matches_frames_judge`, and `builds_report_line_satisfies_frames_build_gates` all pass).
- Local `frame-build` repro on the build host (`MORK_SOFTWARE_RENDER=1 scripts/frame-players.sh build`, not a measurement):
  - `walk stationary: eligible 292, comparable 192, corrected 1 (0 on the wire, 0 state only), unmatched 98 unshown and 0 overtaken, stalls 98, fallbacks 4 entered and 5 left (5 jumps)`
  - `builds predicted: sent 45, judged 30 landed / 0 denied / 15 unjudged (14 fallback / 0 unready / 1 crowded / 0 full-frame / 0 no-slot / 0 table-full), outcomes 42 landed / 3 denied / 0 unstored / 0 dropped / 0 refused, rollbacks 0, mispredicted 0, missed 0, overlays 43, remeshes 702, slots peak 2, waits 11 (total 4125225 us, max 1021607 us)`
  - `edit-shown [wall]: p95 1.38 s, p99 2.05 s, max 2.09 s`; `queue: 0 refused, at most 4259 out of 16384`.
- Checks:
  - `mise run check`: 8 s of 60 s budget (pass)
  - `mise run analysis`: 11 s of 60 s budget (pass)
  - `mise run test`: 91 s suite (148 s wall incl. builds) unmeasured (budget 151 s, 1217 Rust tests + 9 doc tests + Linux/ASan client/unit/UI/window suites, 51 server tests unchanged; pass)
  - `dev-proc check`: <1 s (pass; `ok (1 root)`)
- Carbon review: fix first (2 Must, 2 Should, 1 Nit), then verify: merge; its Nit applied in 6fd4a3d5
- CI 49346632810 on 41302aca: analysis 20 s, suite 110 s; measured suite on 6fd4a3d5: 116 s of 151 s (other processes 3.1 %)
- merged dc163efc: check 13 s, analysis 13 s, suite 94 s (1224 Rust tests, unit 1564, ui 631), dp check ok

## Harvest
- [x] perf: fixed `walk.network.live_bytes_growth` window (bookend floors over `walk` instead of single-instant snapshot after `build`) and exposed per-cause unjudged counts on `builds predicted:`; no runtime performance change in this task. Gap left: interactive `Edit`/`Overlay`/repair-`Install`/shown-`Mesh` jobs share a single FIFO worker queue (`core/src/workers.rs#Pool`) and round-robin `Tables::meshing` list with initial 14,157-chunk streaming, causing multi-second shown-slot waits and `EditQueue` overflow -> fallback during initial streaming; recorded as B-YINKYJDCGP5NEBNM.
- [x] backlog (perf), B-YINKYJDCGP5NEBNM: edits and shown meshes near the player wait behind streaming. Traps the verdict review found: a cap on queued streaming jobs makes `mesh_listed` stop on NoRoom; the `retry_entries` stack is LIFO and would invert nearest-first; a client-side option paces un-emitted distant wants near `answers_in_flight`; D-AHGQ7ATNXARUGNTS's ring-safety argument rests on the FIFO order

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 addressed Carbon review findings (reverted `SIGNED_FIGURES`, switched `Crowd::walk` to bookend floor windows with `WalkFloor` + fail-first test, trimmed `Crowd::walk` doc comment, fixed seat attribution in `STATE.md`, reworded `MORK_BUILDS_REPORT_BYTES` as ceiling)
- 2026-12-14 carbon verify: merge; its Nit applied (floor window from TICK_HZ, const assert covers MEASURED.walk)
- 2026-12-14 phase execute → finalize
