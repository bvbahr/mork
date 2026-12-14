---
phase: finalize
parent: U-MTZREF7D7WPMUOWO
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'Code: the fail-first tests of DESIGN.md §5.1 (mid-walk WalkReport::clear, predict live() agrees with record, mork_core_prediction_counts_clear, settle_test.c) were each seen to fail before their fix and pass after; the walk/builds report tests of §5.2 and S5''s harness tests pass'
  - The release build succeeds with no test-only gate on the clear path, header.sh emits MORK_NODISCARD for the new call, lint-c is clean and harness run client-test passes
  - check and analysis each within 60 s, timeout 10m mise run test within 151 s, C unit step grows by milliseconds only
  - 'A local software-rendered frame-players.sh build shows connect-to-settled and settled: in client and seats 5-7 logs, exactly one builds predicted: line and passing gates; frame-players.sh eyes prints no settled line'
  - A valid deploy frame-build run at rtt-100 from the merge commit (not void, gates pass, mark connect-to-settled, seats 5-7 settle no later than the window client, settled sent >= 30), with scenario-world passing from the same commit; the result is read against DESIGN.md §5.7/§5.8 and recorded either way
---

# task/frame-build-settled

## Purpose
frame-build's builders build only once the view has settled (coarse view meshed, near meshed latched, replay live), and the run counts from then, so a valid reference-machine run at rtt-100 shows whether af39b39c's 20/45 unjudged builds and 2.25 s shown-slot waits came from the join. predict-build PLAN step 4.

## Scope
In and Out: DESIGN.md's Scope and §6 (frame-players.sh `build` names its on-work timings through S5's `--on-work`; tools/harness/src/frames.rs and scripts/frames.sh stay untouched; S7 carries `--settle` into the harness).

## Context & constraints
DESIGN.md's Context and constraints. Owner call: none before the measured run; the owner sheet (does building during the join have to feel the same?) and play at rtt-100 follow a passing run.


## Next
Merged on main; deploy frame-build and scenario-world from the merge commit on the measuring host at rtt-100, judge against DESIGN §5.6–5.8, fill Harvest perf

## Evidence
- Fail-first `core/src/predict.rs#live_agrees_with_record`: failed against stub `live() -> false` (`live after seed`), passed after implementing `Predictor::live()` and wiring `record()` to `self.live() && !hole`.
- Fail-first `capi/src/state.rs#mid_walk_clear_keeps_moving_phase_and_zeroes_clipped`: failed before `Schedule::clear_clipped` (`clipped` 2 != 0) and failed against `WalkReport::reset()` (`path 0.000 m over 0 ticks (1 words)` instead of `path 0.250 m over 1 ticks (1 words)`). Fix round 1 dropped the spent pre-clear tick-101 `walk` and asserted `walked.outcome == MorkWalkOutcome::Sent`; mutation trials proved it bites: removing `self.moving` and `self.moving_from_tick` from `WalkReport::clear` failed (`expected post-clear steps 8 in moving line, got: ... steps 7`), and separately removing `self.told_tick` failed (`expected moving header 'walk moving: path 0.250 m over 1 ticks (1 words), ', got: walk moving: path 0.250 m over 1 ticks (2 words), ...`); restored, it passes.
- Fail-first `capi/tests/c_api.rs#prediction_counts_clear_checks_handle_and_zeroes_counts`: failed against no-op stub (`seeds: 1` != `0`), passed after wiring `mork_core_prediction_counts_clear` to `CoreApi::clear_prediction_counts`.
- `capi/src/walk_report.rs` tests (all 5, including `builds_report_line_matches_frames_judge`, `builds_report_line_satisfies_frames_build_gates`, `walk_report_text_satisfies_frames_walk_gates`, `worst_case_reports_fit_their_bounds`): pass with `MorkPrediction.live`.

- Fail-first `client/src/settle_test.c`: failed 3 of 7 checks against stub `near_meshed && playable` (coarse unmeshed, `live == 0`, underflow guard `view_distance_meshed < near_meshed`), passed (`unit-test: 1571 checks, 0 failed`) after implementing `settle_view_settled`.

- `scripts/build.sh` (release) passed; generated header emits `MORK_NODISCARD MorkResult mork_core_prediction_counts_clear(struct MorkCore *core);`; `scripts/lint-c.sh rules` and `scripts/lint-c.sh analysis` clean (exit 0).
- `mise run check`: 7 s / 60 s (pass); `mise run analysis`: 10 s / 60 s (pass); `dev-proc check`: `ok (1 root)`.
- `timeout 10m mise run test`: 91 s / 151 s (pass; 1240 Rust tests including S5's harness/--on-work tests, `unit linux` 1571 checks 1 s, `unit asan` 1571 checks 2 s, `client linux` and `client asan` including other-digest client pass).
- Local software-rendered data point `MORK_SOFTWARE_RENDER=1 MORK_RUN_DIR=/scratch/agent1/mork/U-TLC3F3CCFHLA7CND/frame-build scripts/frame-players.sh build`: exit 0 (gates pass), `mark connect-to-settled: 8313.406 ms`, `settled: at server tick 597, 202 ticks heard`; seats 5–7 settled at ticks 402, 432, 497 (all with `mark connect-to-settled` and `settled:`); `settling walk stationary:` + `settling refetches:` printed; exactly 1 `^builds predicted: ` line (`sent 48, judged 48 landed / 0 denied / 0 unjudged, outcomes 48 landed, overlays 53, remeshes 1152, slots peak 2, waits 0 (total 0 us, max 0 us)`); `refetches: chunks 1, columns 1, digests differing 0`; `walk stationary:` stalls 2, fallbacks 1 entered / 1 left; `worker-latency` p99 11648..11775 us.
- Local software-rendered `MORK_SOFTWARE_RENDER=1 MORK_RUN_DIR=/scratch/agent1/mork/U-TLC3F3CCFHLA7CND/frame-eyes scripts/frame-players.sh eyes`: exit 0, zero `settled` lines in client or seat logs.
- Review 1 (carbon): fix first, 0 Must, 1 Should (spent-claim walk left WalkReport::clear's moving seed untested), 2 Nit; all fixed in fb7d0abe with mutation trials failing then passing
- Merged as 7d95b930: check, analysis, test (suite 92 s of 151) and dp check pass on the merged result
- Measured on the reference machine (097a9f47, code of 7d95b930; rtt-100, powersave, others 0.2 %): frame-build exit 0, not void, unsynced gates pass; mark connect-to-settled 11697 ms; seats 5–7 settled at server ticks 737/782/803, before the windowed client's 880; settled builds sent 49. Criterion 7 holds, diagnosis confirmed: (a) fallback+unready 0, no-slot/table-full/full-frame 0 (1 crowded); (b) waits max 8190 us; (c) stationary fallbacks 0 <= refetches 0; (d) stalls 0 (af39b39c: 213). scenario-world from the same commit passed (tick p95 5887 us 74 %, join 3.23 s 65 %, steady 145 kbit/s 57 %, burst 5054 kbit/s 63 %).

## Harvest
- [x] perf (closing commit): frame-build now reads builds, waits and frame time over a settled window: `connect-to-settled` (coarse view meshed, near meshed latched, replay live) plus 600 ticks. Before, it read a whole visit that was 38–53 % join.
  - Result on the reference machine at 097a9f47 (7d95b930's code), rtt-100, powersave, others 0.2 %: settled 49 sent, unjudged 1 (0 fallback / 0 unready / 1 crowded), waits 1 max 8190 us, stalls 0, fallbacks 0, refetches 0, edit-shown p95 45 ms, worker-latency p99 125 ms, frame p99 3999 us (thread cpu). Settled 11.7 s after connect.
  - Against af39b39c's whole visit: 20/45 unjudged, waits max 2.25 s, worker-latency p99 2.75 s.
  - Cost: one view byte, one C API call, zero allocations, no runtime change to the game.
  - Gap left: B-YINKYJDCGP5NEBNM.
- [x] backlog (B-O5JWFV5NJAD2Z6LT): frame-eyes, frame-walk and the beam runs still read whole visits that include the join (L-IB7KYENKBAM3YMSW); moving them to `--settle` changes their scenarios baselines, so it is a separate step, linked to B-DA4DK4U6PXFMSSZW.
- [x] learning (L-4FEEEE7B4GDT2PWT; L-IB7KYENKBAM3YMSW amended): playable and near-meshed are not a settled view: coarse meshing drains for 2-3 s after both, and a build made then is judged against a worker queue seconds deep. Amend L-IB7KYENKBAM3YMSW's refs to the settled leg.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 core/capi: Predictor::live(), MorkPrediction.live, Schedule::clear_clipped, WalkReport::clear, mork_core_prediction_counts_clear (all fail-first tests red → green)
- 2026-12-14 client/src/settle.{h,c} and settle_test.c added (fail-first red → green, 1571 checks 0 failed)
- 2026-12-14 wired --settle into launch, visit, headless_main, window_main, and frame-players.sh build; release build and lint-c clean
- 2026-12-14 verified criteria 1–5: check (16 s), analysis (11 s), full suite (91 s), dev-proc check ok, local software-rendered frame-players.sh build (48/48 judged, 0 waits) and eyes (no settled line)
- 2026-12-14 fix round 1: fixed mid-walk clear test to assert `Sent` and proved it bites on `moving`/`moving_from_tick` and `told_tick`, tightened doc comments to state why/cue `settle.h`, inlined `DESIGN.md` §7 `perf:` sub-bullets into `STATE.md` Harvest; check (7 s), analysis (10 s), full suite (91 s), dev-proc check ok
- 2026-12-14 phase execute → finalize
