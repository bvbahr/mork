---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - frames_judge's window reasons, frames_gates, frames_held, frames_checked, frames_unsynced_gates, frames_p50 and frames_reported_on_work's worker-job row live in the harness, called by frames.sh through `harness frames judge` until S7
  - one reader of the client's report lines serves frames, trial/logs.rs and timing.rs, with a PILLARS.md Agreements row; window-smoke's client log is read through it
  - measure-test.sh's frames_judged and frames_unsynced_gates cases are unit tests, mapped one by one in Evidence; capi's builds_report_line_matches_frames_judge and its Agreements row are repointed to the harness reader
  - the functions are gone from frames.sh and their cases from measure-test.sh; check, analysis, test (with the measurement glue step's time) and dev-proc check pass
---

# task/harness-frames-judge

## Purpose
harness-process S5: the frame runs' judgement moves from frames.sh into the harness, with one reader of the client's report lines shared with trial/logs.rs and timing.rs.

## Scope
In:
- Move `scripts/frames.sh`'s frame judgement (`frames_judge`'s window void reasons, `frames_gates`, `frames_held`, `frames_checked`, `frames_unsynced_gates`, `frames_p50`, their constants, and `frames_reported_on_work`'s `timing worker-job [` row) into `tools/harness/src/frames.rs`, exposed via `harness frames judge` and `harness frames held` until S7/S8 move supervision.
- Add one shared client report-line reader (`tools/harness/src/report.rs`, exported with `timing.rs` via `tools/harness/src/lib.rs`) serving `frames.rs`, `trial/logs.rs`, `window.rs`, `run/window_smoke.rs` (including `memory … frozen:`, `untimed gpu frames:`, `shot:` and `display:` lines), and `capi/src/walk_report.rs#builds_report_line_matches_frames_judge`.
- Replace `scripts/measure-test.sh`'s `frames_judged` (21 cases) and `paced` / `frames_unsynced_gates` (5 cases) with Rust unit tests in `tools/harness/src/frames.rs`, delete the moved functions/constants from `scripts/frames.sh`, update `scripts/{pitch,walkers,action}.sh` to call `harness frames held`, and update `PILLARS.md` Agreements and report-line comments (`client/src/{report,measure,display}.h`, `scripts/frame-players.sh`, `tools/harness/src/trial/logs.rs`).

Out:
- Frame run supervision (`frames_run`, `frames_shoot`, `frames_seat`, `frames_walk_gates`, `frames_build_gates`), which move in S7/S8.
- Editing durable `.work/` records or other units' records (listed in Harvest for the lead to repoint on main).

## Context & constraints
- Parent slice: `.work/slice/U-H5C44NOYC7ZSJ7F6-harness-process/` (`PLAN.md` S5, Q1–Q8, Records row S5).
- Parallel branch `task/harness-window-ui` (S4) edits `main.rs` and `sys.rs`; `main.rs` edits are kept minimal (`mod frames;`, `use mork_harness::{report, timing};`, `USAGE`, and `["frames", ..]` dispatch).
- `task/predict-build-findings` (`dc163efc`, now on `main`) added six per-cause unjudged counts to `builds predicted:`; `report.rs#parse_builds_predicted` requires that breakdown (`UnjudgedCauses`), and `capi/src/walk_report.rs#builds_report_line_matches_frames_judge` checks it.
- `tools/harness` keeps zero workspace dependencies (`mork-capi` depends on `mork-harness` only under `[dev-dependencies]` for `builds_report_line_matches_frames_judge`).

## Next
Merged to main; finalize: harvest, then close.

## Evidence
- **Checks and test suite (local unmeasured on build host, after review 1 fixes on rebased `main`):**
  - `mise run check`: **6 s** of 60 s budget (pass).
  - `mise run analysis`: **10 s** (`c analysis: 4 s`, `shell analysis: 6 s`) of 60 s budget (pass).
  - `mise run test`: unmeasured suite **92 s** of 151 s budget (1235 Rust tests passed, 0 failed; `rust tests` 46 s / 232.9 test-seconds; `measurement glue` 11 s; `window without assets` 6 s reading the real client log through `ClientReport::read`; `window play` 4 s).
  - End-to-end frame run (prior commit): `MORK_SOFTWARE_RENDER=1 scripts/doll-grounded.sh` passed (exit 0) through `frames.sh` → `harness frames judge`.
  - `dev-proc check`: 0 errors on this unit; 5 expected ref errors on durable records (`D-5Z5Q2DZOX7OJWKY5`, `D-XDQ52J3CWCCNGQVL`, `L-OZNIB5CZTFPYQMXY`) that only the lead edits on main (listed in Harvest).
- **Review 1 (`U-EYJXBZEFX6UQF5I7-review1.md`, verdict: fix first) fixes:**
  1. Required `UnjudgedCauses` in `report.rs#parse_builds_predicted`, moved the causeless `builds predicted:` line to malformed cases, and updated `capi/src/walk_report.rs#builds_report_line_matches_frames_judge` to expect `crowded: 1`.
  2. Added repeatable `--on-work <timing>` to `harness frames judge`, `on_work_timings` on `JudgeOptions` (used by `gates` and `is_reported_line`), `frames_reported_on_work` forwarding in `scripts/frames.sh#frames_judge`, and unit test `frames::tests::on_work_list_overrides_default_requirements`.
  3. Widened `PILLARS.md` Agreements rows (`display_line`, `actors_scene`, `frames.rs`, `capi/src/walk_report.rs` ↔ `report.rs`) and completed Harvest's record-repoint list (`D-ECQHIVSISCPWTPCY`, `D-5Z5Q2DZOX7OJWKY5` prose, `D-ZSEFQBKWHLFDFIZB`, and `L-EDMZOHMXVC3V3ADM` note).
  4. Added `frames held` / `frames judge` / usage-error CLI dispatch coverage in `tools/harness/src/main.rs#the_scripts_arguments_reach_the_commands_in_their_order`.
  5. Removed stale `#[allow(dead_code)]` in `window.rs`, routed `window_smoke.rs` and `window_play.rs` `shot:`/`mark` checks through `report::parse_shot` / `report::parse_mark`, updated module doc comments in `main.rs` and `walk_report.rs`, and added the rationale comment in `capi/Cargo.toml`.
- **`measure-test.sh` case-to-test mapping (26 removed shell cases → `tools/harness/src/frames.rs` unit tests):**
  - `frames_judged` lines 188–213 (8 void-precedence cases: holds+gate fail, power changed+gate fail, short window+gate fail, power changed+client fail, short window+client fail, holds+client fail, llvmpipe on named display loaded+client fail, measured loaded+gate fail) → `frames::tests::frame_judge_voids_measurements_before_client_or_gate_failures`.
  - `frames_judged` lines 214–220 & 256–259 (5 evidence & llvmpipe cases: evidence loaded+gate fail, evidence loaded+client fail, evidence short window+gate fail, evidence llvmpipe on named display, evidence llvmpipe off display) → `frames::tests::frame_judge_leaves_evidence_unjudged_and_enforces_software_renderer_rules`.
  - `frames_judged` lines 230–253 (8 memory-at-exit & shot-held cases: viewpoint held, missing memory at exit, unread resident memory, shot no viewpoint, viewpoint shot after session ended, eyes shot held, eyes shot missing, eyes shot after session ended) → `frames::tests::frame_judge_enforces_memory_at_exit_and_held_shots`.
  - `paced` / `frames_unsynced_gates` lines 275–280 (5 cases: integrated GPU 887/575, Radeon 3551/2495, 120 fps limiter 8333/575, just past work+present allowance, right at work+present allowance; plus vsync-not-off and heavy-work cases) → `frames::tests::unsynced_gates_allow_presenting_cost_and_catch_limiters_and_vsync`.
  - Additional unit coverage: `frames::tests::ticks_mode_requires_work_timings_including_worker_job_and_beam_exposure`, `frames::tests::light_check_requires_every_viewpoint_judged_and_each_needed_kind_present`, `frames::tests::synced_gate_and_gpu_count_bounds_reject_violations`, plus `report::tests::*` and `capi::walk_report::tests::builds_report_line_matches_frames_judge`.
- Lead: first CI 49352771083 failed builds_report_line_matches_frames_judge (unjudged_causes after the rebase onto main's six-cause builds line); carbon review 1 (fix first: 1 Must, 2 Should, 2 Nit) fixed in c04d3d12: unjudged_causes required, per-run --on-work list (frames.sh forwards frames_reported_on_work), PILLARS rows and Harvest list completed; lead checked the diff. Records repointed on the branch (13ab3637) to tools/harness/src/frames.rs, report.rs. Counted measured run of c04d3d12 on the measuring host: 113 s of 151, others 2.5 %, powersave. Rebased onto S4's merge (main.rs usage and crate doc joined).

## Harvest
- [x] perf: moved 26 shell subcases (`frames_judged` and `paced`) from `scripts/measure-test.sh` into 0.00 s Rust unit tests and replaced `capi`'s `bash -euc` subprocess in `builds_report_line_matches_frames_judge` with an in-process `mork_harness::report::ClientReport::read` call; `check` 6 s / 60 s, `analysis` 11 s / 60 s (`shell analysis` 7 s → 6 s), `test` 92 s / 151 s unmeasured on build host. No runtime game performance surface; counted `suite-measure` and harness build ceiling are taken at slice close (S9).
- [x] process (done on the branch in 13ab3637; L-EDMZOHMXVC3V3ADM noted in the parent PLAN for S8): lead to repoint durable records and backlog on main at merge: `D-5Z5Q2DZOX7OJWKY5` (`scripts/frames.sh#frames_unsynced_gates` → `tools/harness/src/frames.rs#unsynced_gates`, `scripts/frames.sh#frames_present_allowance_us` → `tools/harness/src/frames.rs#PRESENT_ALLOWANCE_US`, `scripts/measure-test.sh#paced` → `tools/harness/src/frames.rs#unsynced_gates_allow_presenting_cost_and_catch_limiters_and_vsync`, plus `read_if` and `Consequences` prose still naming `frames.sh` and `measure-test.sh`), `D-XDQ52J3CWCCNGQVL` (`scripts/frames.sh#frames_checked` → `tools/harness/src/frames.rs#check_light`), `D-4DCUEZRCVRYPM5K4` (`scripts/frames.sh#frames_judge` → `tools/harness/src/frames.rs#judge`), `D-ECQHIVSISCPWTPCY` (`Context` prose citing `(frames.sh)` for window-not-whole voiding → `tools/harness/src/report.rs#void_reason` / `tools/harness/src/frames.rs`), `D-ZSEFQBKWHLFDFIZB` (`refs:` `tools/harness/src/trial/logs.rs#Queue` → `tools/harness/src/report.rs#Queue`), `L-OZNIB5CZTFPYQMXY` (`scripts/frames.sh#frames_unsynced_gates` → `tools/harness/src/frames.rs#unsynced_gates`), and `B-NDUF6IGMNBTIMFDF` (prose citing `frames_judge`). Note: `L-EDMZOHMXVC3V3ADM` waits for S8 because `scripts/measure-test.sh` still defines `judged_stamp`.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 moved frame judgement (`frames.rs`) and shared client report reader (`report.rs`, `lib.rs`) into `tools/harness`; updated `frames.sh`, `pitch.sh`, `walkers.sh`, `action.sh`, `measure-test.sh`, `window_smoke.rs`, `trial/logs.rs`, `window.rs`, `capi/src/walk_report.rs`, `PILLARS.md` and report-line comments; check (6 s), analysis (11 s), test (92 s, 1234 passed) and `doll-grounded.sh` green
- 2026-12-14 addressed all 5 findings from review 1 (fixed `UnjudgedCauses` requirement & capi agreement test after rebase onto `dc163efc`, added `--on-work` per-run timings and `frames_reported_on_work` forwarding, widened `PILLARS.md` Agreements and Harvest record-repoint list, added `frames` CLI dispatch tests in `main.rs`, cleaned up `allow(dead_code)`, `parse_shot`/`parse_mark` usage, doc comments, and `capi/Cargo.toml`); check (6 s), analysis (10 s), test (92 s, 1235 passed) green
- 2026-12-14 phase execute → finalize
