---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'everything PLAN.md S6 lists under Adds, Deletes and Edits is in the tree: one run table in tools/harness, harness runs --list/--measurements/--drawn/--recorded answering for bundle-run.sh, budget.sh''s budget_run_measures asking the harness, the lists gone from bundle-run.sh'
  - unit tests of the table's answers replace measure-test.sh's reclassed cases, including a run taken out of the measurements neither waiting nor being judged; measure-test.sh's measures rows and checkout.rs's CI tests pass
  - D-C7EIVDWGT2AQC2Z7 is superseded and D-EO3FNQ5PABCIKKM3's lists clause amended (owner's Q3), with the PILLARS Agreements row; check, analysis and the suite pass, the measured suite within 151 s
---

# task/harness-run-table

## Purpose
harness-process step S6: bundle-run.sh's run lists move into one table in the harness (PLAN.md S6, owner's Q3).

## Scope
In:
- Move `scripts/bundle-run.sh`'s run lists (`runs`, `measurements`, `drawn`, `recorded`) into one table in `tools/harness/src/runs.rs`, exposing `harness runs <--list|--measurements|--drawn|--recorded>` and `harness runs measures <run>`.
- Have `scripts/bundle-run.sh` delegate `--list`, `--measurements`, `--drawn`, `--recorded` and run-name validation to `harness runs`, removing the four list variables from `bundle-run.sh`.
- Have `scripts/budget.sh`'s `budget_run_measures` and `budget_run_listed` ask `harness runs`, and have `harness run-verdict`, `harness run-tell`, and `harness run-wait` read whether a run measures from `runs::TABLE` in-process (removing `budget_answer` and the `<measures|nothing>` CLI word).
- Replace `scripts/measure-test.sh`'s `reclassed` cases with unit tests of the run table (including that a run taken out of measurements neither waits nor is judged), and add a checkout agreement test in `tools/harness/tests/checkout.rs` between `bundle-run.sh`'s `case` arms and `runs.rs`.
- Update `PILLARS.md`'s Agreements row, supersede `D-C7EIVDWGT2AQC2Z7`, amend `D-EO3FNQ5PABCIKKM3`'s lists clause in place, and repoint code/doc references found by `rg`.

Out:
- Moving `bundle-run.sh`'s process tree (`kill_tree`, step 3: `B-4O4VMLQQ3L2N3C5S`).
- Adding how each run executes to the table (steps S1, S3–S5, S7–S8).
- Checking that every drawing script is in `drawn` (`B-4KMG5G4TFWBF2BCX`, closes at S8).

## Context & constraints
- Owner's Q3 call (`2026-12-14`): move `bundle-run.sh`'s lists into `tools/harness` now in step S6, superseding `D-C7EIVDWGT2AQC2Z7` and amending structural `D-EO3FNQ5PABCIKKM3` in place; neither is a cornerstone.
- Runs in parallel with step S1 (`task/harness-supervisor`), which also touches `tools/harness/src/main.rs`'s `USAGE`, `scripts/bundle-run.sh`, and `scripts/measure-test.sh` in different places; keep edits there small and local, and avoid touching `sys.rs`.
- `tools/harness` depends on nothing in the workspace (`D-SW75FPCZYXXXX77O`).
- `bundle-run.sh --list/--measurements/--drawn/--recorded` may be called both in a checkout (where `MORK_OUT`/`CARGO_TARGET_DIR`/`MORK_HARNESS` must be respected so `cargo run` never writes to `$here/target`) and in a bundle (where `MORK_OUT=$here/out` locates `out/linux/mork-harness`).
- Check and analysis stay within 60 s each; the suite stays within 151 s.


## Next
Ready for unit review and integration on `task/harness-run-table`.

## Evidence
- **Run table & CLI (`tools/harness/src/runs.rs`, `main.rs`, `verdict.rs`, `wait.rs`, `bundle-run.sh`, `budget.sh`, `scenarios.sh`):**
  - `tools/harness/src/runs.rs` holds all 46 named runs in `TABLE` (`name`, `measures`, `drawn`, `recorded`) and exposes `harness runs <--list|--measurements|--drawn|--recorded>` and `harness runs measures <run>`.
  - `scripts/bundle-run.sh` delegates `--list`, `--measurements`, `--drawn`, `--recorded` and run validation to `harness runs` (the four shell list variables are deleted).
  - `scripts/budget.sh`'s `budget_run_measures` and `budget_run_listed` ask `harness runs`; `budget_answer` and the `<measures|nothing>` CLI word on `run-verdict` / `run-tell` are removed as `verdict::run_verdict`, `verdict::run_tell` and `wait::run_wait` read `runs::TABLE` in-process.
- **Tests (`tools/harness/src/runs.rs`, `tools/harness/src/lock.rs`, `tools/harness/tests/checkout.rs`, `scripts/measure-test.sh`):**
  - `mork-harness` unit & integration tests, including:
    - `runs::tests::every_run_in_the_table_is_unique_and_recorded_runs_measure`
    - `runs::tests::the_lists_filter_the_table_by_flag`
    - `runs::tests::whether_a_run_measures_follows_the_table_and_the_display_environment`
    - `runs::tests::a_run_taken_out_of_the_measurements_neither_waits_nor_is_judged` (replaces `scripts/measure-test.sh`'s `reclassed` cases, including asserting `lock::Held::Exclusive` when given a lock)
    - `lock::tests::a_non_measuring_run_takes_the_lock_exclusively_without_a_time_limit`
    - `bundle_run_handles_every_run_in_the_harness_table` (`tools/harness/tests/checkout.rs`, verifies `bundle-run.sh`'s `case "$run" in` arms match `harness runs --list`)
    - `ci_keeps_the_reports_the_scripts_ask_for`, `ci_runs_the_gates_and_names_executable_tasks`
  - `scripts/measure-test.sh`: all `measures` rows, failing-harness fatal checks for `budget_run_measures` and `budget_run_listed`, missing-bundle-harness non-leak check for `bundle-run.sh --list`, `refusing-bundle`, `trial-bundle`, `deploy`, and `gated` cases pass.
- **Records & PILLARS:**
  - Superseded `D-C7EIVDWGT2AQC2Z7` with `D-I3UKZSZE2QMU7C2C` (prose kept to ownership boundary and why, symbols in `refs:`).
  - Amended structural `D-EO3FNQ5PABCIKKM3`'s lists clause in place (importance kept `structural`).
  - Updated `PILLARS.md` Agreements row for `scripts/{test,budget,bundle,bundle-run,deploy}.sh` ↔ `tools/harness/src/{identity,runs,stamp,verdict,wait}.rs`.
  - Repointed remaining hits across `scripts/deploy.sh`, `scripts/frames.sh`, `tools/harness/src/verdict.rs`, `D-RU5OXNOXJ2EKDEIZ`, `D-V5L3RY3OGNJDL3DT` (with `tools/harness/src/runs.rs` in `refs:`), `D-ZPKOLVF6FK4D3ZIK` (with `tools/harness/src/runs.rs` in `refs:`), `B-4O4VMLQQ3L2N3C5S`, `B-4KMG5G4TFWBF2BCX`, `B-CIRWSNYZCCMJIJB7`.
  - Open unit docs still citing `bundle-run.sh`'s lists (left for their owners): `slice/harness-process/STATE.md:38,79`, `slice/test-shape/{PLAN.md:75,DESIGN.md:349}`, `slice/predict-walk/STATE.md:159`.
- **Verification on the build host (unmeasured, before at `7e82e9d8` vs after):**
  - `mise x -- mise run check`: before `17 s` of 60 s budget → after `6 s` of 60 s budget (warm cache).
  - `mise x -- mise run analysis`: before `12 s` of 60 s budget (`shell analysis: 7 s`, `c analysis: 5 s`) → after `17 s` of 60 s budget (`shell analysis: 10 s`, `c analysis: 7 s`).
  - `mise x -- mise run test`: before `87 s` of 151 s budget (`measurement glue: 4 s`, `rust tests: 47 s`, 1190 tests, 239.5 test-seconds) → after `98 s` of 151 s budget (`measurement glue: 5 s`, `rust tests: 55 s`, 1196 tests, 280.1 test-seconds). Note: build-host load varies across unmeasured runs; measured suite run within 151 s runs on the measuring host / CI at integration.
  - `dev-proc check`: `ok (1 root)`.
- Fixed tip 5a09d8bb: measured 118 s of 151 (others 2.6 % / 3.1 %); CI 49315048024 green (check 20 s, analysis 18 s, suite 105 s); carbon verify: merge, no findings. Merged tree: check 9 s, analysis 11 s, suite 85 s, dev-proc check ok.

## Harvest
- perf: no game runtime performance surface — only harness metadata and shell-to-harness dispatch (`measurement glue: 4 s → 5 s`, `check: 17 s → 6 s`, `analysis: 12 s → 17 s` unmeasured on the build host).
- [x] decision: D-I3UKZSZE2QMU7C2C (supersedes D-C7EIVDWGT2AQC2Z7); D-EO3FNQ5PABCIKKM3 amended in place (structural).

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 moved bundle-run.sh run lists into tools/harness/src/runs.rs, wired harness runs / run-verdict / run-tell / run-wait and budget.sh, replaced reclassed with unit tests, added checkout.rs agreement test, superseded D-C7EIVDWGT2AQC2Z7 with D-I3UKZSZE2QMU7C2C, amended D-EO3FNQ5PABCIKKM3, and verified check/analysis/test/dev-proc check
- 2026-12-14 addressed unit review (Must 1–3, Should 4–5, Nit 6): fatal harness errors in budget_run_measures/budget_run_listed, bundle-run.sh MORK_OUT isolation when bundle harness is missing, exclusive lock acquisition in wait::run_wait/run_wait_for for non-measuring runs (with lock::take_exclusive and exclusive-lock assertion), D-I3UKZSZE2QMU7C2C prose/refs and D-V5L3RY3OGNJDL3DT/D-ZPKOLVF6FK4D3ZIK refs, stale comments/dead gated checkout scaffolding removed, PILLARS Agreements row updated, and before/after timings recorded
- 2026-12-14 phase execute → finalize
