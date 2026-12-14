---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - Every test of DESIGN.md passes, and the ones marked written first were seen to fail before their code
  - rg finds no live reference to a deleted script or frames_check* outside .work history
  - Locally, MORK_SOFTWARE_RENDER=1 harness run passes doll-grounded, sky-day, glow and coarse-look-48 (shots in its viewpoints folder), and darkened-actors passes by failing; each stamp is ended and the verdict printed before any failure
  - CI is green, Scenarios included, running the same nine check runs
  - check and analysis each within 60 s with local totals before and after; timeout 10m mise run test within 151 s; the new integration tests start no Xvfb and use no sleeps
---

# task/harness-frame-checks

## Purpose
Move the stamped-run gate and a frames runner into the harness, and run the 19 frame check and evidence runs (doll-grounded, glow, sky, darkened, coarse-look) from its run table, deleting their five scripts

## Scope
In: `tools/harness/src/run/gate.rs` (stamped-run gate), `tools/harness/src/run/frame_run.rs` (19 check/evidence run definitions and runner), `runs::How` and `run::dispatch`, prerequisites (`Player::playing`, `Layout::{client,server}_identity`, `ViewTiming` `check_settle_frames` and `viewpoints`, `process::reap_descendants`, `frames::judge_with`, `WindowClient` clearing `vblank_mode`, `SLOWEST_DRAWN_FRAME`), caller updates (`bundle-run.sh`, `ci.yml`, `frames.sh`, content headers, doc comments), deletion of the five scripts and `frames_check*`, and unit/integration tests.
Out: Measured frame runs (`frame`, `frame-unsynced`, `frame-players`, `crowd`, `dig`), unsynced/window-mode/`--eyes`/`--on-work`/`frames_run_gates`/`ServerOptions.extra_args`, deleting `frames_run`/`frames_judge`/`harness frames judge` (all left to S7b).

## Context & constraints
- Follows `DESIGN.md` and slice `PLAN.md` (Q1–Q4, Q7).
- `D-V5L3RY3OGNJDL3DT` (void before failed, nothing ends a stamped run between begin and end), `D-XDQ52J3CWCCNGQVL` (check runs judge settled frames), `D-NBONQOCRU2UWE2FN` (drawn display refusal), `L-N4C5LEJ6XSARLJVV` (integration tests share `tests/supervise.rs`).
- Records outside this unit's `.work/` folder are not edited here; repoints are listed in Harvest for the lead at merge.

## Next
Close.

## Evidence
- **Before first change (baseline):**
  - `mise run check`: 16 s of 60 s budget (real 37.7 s; rust dependencies 17 s).
  - `mise run analysis`: 10 s of 60 s budget (real 10.6 s; shell analysis 6 s).
- **Fail-first tests written and observed failing before implementation:**
  1. `window::tests::view_timing_rejects_malformed_view_json`: accepted `view.json` missing `check_settle_frames`.
  2. `server::tests::player_playing_tracks_whether_a_joined_seat_is_still_running`: panicked on `assert!(player.playing())` against stub.
  3. `checkout::the_harness_layout_agrees_with_env_deploy_and_trial`: failed `client_identity:linux` assertion against empty stub path.
  4. `run::gate::tests::*` (8 step-order/refusal/signal/truncate tests + 1 end-to-end `gate_voids_failed_measuring_run_before_reporting_failure`): all 9 failed against stub `run_steps`.
  5. `run::frame_run::tests::*` (`all_nineteen_frame_run_definitions_match_their_specification`, `guard_derivation_counts_check_settle_frames_and_keeps_server_above_client`, `darkened_mapping_accepts_only_clean_darker_pixel_failures`): failed against stubs (`client_args` returned `[]`, `compute_guards` returned `0ns`, `map_darkened` passed `Ok(())` through).
- **After final change (fix round 1):**
  - `mise run check`: 6 s of 60 s budget.
  - `mise run analysis`: 12 s of 60 s budget (c analysis 6 s, shell analysis 6 s).
  - `timeout 10m mise run test`: 88 s of 151 s budget (unmeasured local run; rust tests 48 s, 1258 tests; new `tests/supervise.rs` integration tests start no Xvfb and use no sleeps).
  - `process::tests::process_stop_ends_surviving_group_member_after_leader_already_exited`: 50/50 passed (`cargo test -p mork-harness --bin mork-harness ... -- --exact` repeated 50 times).
  - Local `MORK_SOFTWARE_RENDER=1 mise run harness -- run <name>`:
    - `doll-grounded`: passed, stamp ended (`ticks-after`, `gpu`, `render-path`).
    - `sky-day`: passed, stamp ended.
    - `glow`: passed, stamp ended.
    - `darkened-actors`: passed by failing (`darkened: the light check failed the run whose actors was darkened`), stamp ended.
    - `coarse-look-48`: passed, stamp ended, 5 viewpoint shots in `<run_dir>/coarse-look-48-viewpoints/` (`down-west.png`, `east.png`, `horizon.png`, `north.png`, `ridge.png`).
  - `rg 'doll-grounded\.sh|glow\.sh|sky\.sh|darkened\.sh|coarse-look\.sh|frames_check' . .github`: zero hits outside `.work/`.
  - `dev-proc check`: only the expected broken ref `L-FH5GKM55Y3M6E3HQ -> scripts/glow.sh`, listed in Harvest for the lead to repoint on main at merge.
- Lead review: carbon verdict merge (0 Must, 1 Should, 3 Nit), all applied in b05f21cd with the flaky surviving-group-member test made FIFO-synchronised (50/50). Branch CI 49374905565 green on linux, windows and windows-run (earlier 49371447570 failed only on that pre-existing race). Records repointed at merge: L-FH5GKM55Y3M6E3HQ, D-V5L3RY3OGNJDL3DT, B-7DFWEFYU63FJGLLT, B-ZMJ5UBTQ43G7MLIE.

## Harvest
- [x] perf (closing commit): unmeasured cost only. On main at merge, check took 10 s, analysis 15 s and the suite 96 s of 151 s, against 92 s at the previous merge (7d95b930).
- [x] learning: L-AMCQCTZTQQHZVAVO
- [x] backlog: S7b's scope is in the slice PLAN's S7 item (S7a done, S7b the measured runs) and its S7b records row
- [x] process: L-FH5GKM55Y3M6E3HQ repointed at merge (bddb7f11)
- [x] process: B-7DFWEFYU63FJGLLT repointed at merge
- [x] process: B-ZMJ5UBTQ43G7MLIE noted at merge
- [x] process: D-V5L3RY3OGNJDL3DT gained the gate.rs ref at merge
- [x] process: slice PLAN marks S7a done, records row split into S7a and S7b

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 implemented stamped-run gate (`run/gate.rs`), 19 frame check/evidence run definitions and runner (`run/frame_run.rs`), `runs::How` and `run::dispatch`, prerequisites, and unit + `tests/supervise.rs` integration tests (all fail-first tests observed failing then passing)
- 2026-12-14 updated callers (`bundle-run.sh`, `ci.yml`, `frames.sh`, `budget.sh`, `runs.rs`, `frames.rs`, 15 content headers) and deleted the five moved scripts; `rg` outside `.work/` clean
- 2026-12-14 verified `check` (4 s), `analysis` (10 s), `test` (93 s), five local `MORK_SOFTWARE_RENDER=1` runs, and `dev-proc check`; ready to push for CI
- 2026-12-14 fix round 1: applied review Should and Nits (`server::SEATED_TICKS`, `GLOW_BEAM`/`COARSE_LOOK_48` why comments, private internals and why comments in `gate.rs`/`frame_run.rs`, `truncate_log` helper and missing `visit-result OK` test), fixed FIFO synchronization race in `process_stop_ends_surviving_group_member_after_leader_already_exited` (50/50 passes), and re-verified `check` (6 s), `analysis` (12 s), `test` (88 s), and `dev-proc check`
- 2026-12-14 phase execute → finalize
