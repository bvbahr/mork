---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - everything PLAN.md S1 lists under Adds, Paths, Guards and Deletes is in the tree, and scripts/client-test.sh and env.sh's wine_path are gone; wine_runner and variant_runner stay in env.sh
  - 'each proof PLAN.md S1 lists holds: line-wait unit tests, the HUP/INT/TERM integration test leaving nothing running and no verdict at 128+n, a failed start saying why with its log, the suite''s client linux and client asan steps, MORK_WINE=1 for the windows client-test and the windows unit and ui runs (Evidence), measure-test.sh''s deploy cases green'
  - the harness build baseline (cold and warm dev, release) is taken on the measuring host on S1's base commit under the suite-measure lock, and recorded in the slice's Evidence
  - every reference to what S1 deletes is repointed (rg over the whole tree, PLAN.md's Records list), check, analysis and the suite pass, and the measured suite stays within 151 s
---

# task/harness-supervisor

## Purpose
harness-process step S1: the harness's process supervisor, and client-test moved onto it (PLAN.md S1).

## Scope
In:
- `tools/harness/src/sys.rs`: process-group signal (`signal_group`), `sigaction` handler for HUP/INT/TERM setting a flag polled by waits, `PR_SET_PDEATHSIG` + `process_group(0)` child setup, and non-blocking `waitpid` (`try_wait_any`), each with its SAFETY reason.
- `tools/harness/src/layout.rs`: resolved checkout/bundle layout from env.sh's `MORK_ROOT`, `MORK_OUT`, `CARGO_TARGET_DIR`, `MORK_RUN_DIR` (variants' binaries, compiled content, wine runner, `-data`/`-player` suffixes), held to `env.sh`, `deploy.sh` and `trial.sh` by a checkout test in `tools/harness/tests/checkout.rs` and an Agreements row in `PILLARS.md`.
- `tools/harness/src/process.rs`: `Supervisor` (orphan adoption + signal handlers + descendant reaping on drop) and `Process` (owns a process group, ends and reaps it on drop, panic and caught signal, deadline waits, CR-stripped `wait_for_line` stopping immediately when the process ends, log truncation before spawn).
- `tools/harness/src/server.rs`: server start/end (`listening` address, `sessions:` count check, temporary `-data` cleanup on drop) and headless `Player::join`.
- `tools/harness/src/run/client_test.rs`: `harness run client-test <linux|asan|windows>`, porting `scripts/client-test.sh` one-to-one with named guard constants (`60 s` and `180 s` for `full`).
- `mise-tasks/harness` (mode 100755, no `depends = ["build"]`) and `scripts/env.sh`'s `harness` passing `MORK_OUT`, `CARGO_TARGET_DIR`, `MORK_RUN_DIR` with `MORK_ROOT`.
- Deleting `scripts/client-test.sh` and `env.sh`'s `wine_path` (keeping `wine_runner` and `variant_runner` in `env.sh`), and updating `scripts/test.sh`, `scripts/bundle-run.sh`, `scripts/measure-test.sh`, `PILLARS.md`, `server/tests/support/mod.rs`, `scripts/build.sh`, `scripts/budget.sh`, and content headers.
- `--harness-build` mode folded into `scripts/suite-measure.sh` (`mise run suite-measure -- --harness-build [commit]`) so the lead can take the harness build baseline on the measuring host for an older commit in a temporary worktree and target folder, deleting `scripts/harness-build-measure.sh`.

Out:
- Changing `client-test`'s content sets or moving its guards to content (S2).
- Windowed clients, `frames.sh`, `env.sh`'s remaining process layer (`server_start`, `player_join`, etc.), or `bundle-run.sh`'s run lists (S3–S8).
- Running anything on the measuring host (the lead takes the build baseline).
- Editing `.work/` records, backlog or other units outside this task (reported for the lead to repoint on main).

## Context & constraints
- Step S1 of `slice/harness-process` (U-H5C44NOYC7ZSJ7F6); owner chose the recommended option on Q1–Q8 (Rust table, `mise-tasks/harness`, S1 keeps client-test's guards as named constants, signal-ended runs exit 128+n unjudged).
- Step S6 (`task/harness-run-table`) runs in parallel and also touches `tools/harness/src/main.rs`'s USAGE, `scripts/bundle-run.sh` and `scripts/measure-test.sh`: keep edits there small and local.
- `tools/harness` depends on nothing in the workspace, adds no external crates, and its new integration tests share `tools/harness/tests/supervise.rs` (L-N4C5LEJ6XSARLJVV) with `// wall: guard` / `// wall: pace` marks and FIFO synchronization.
- `server/tests/servers.txt` is untouched (harness tests use stand-ins only).
- `check` and `analysis` stay within 60 s each; the suite stays within 151 s on the measuring host.


## Next
Second verify: merge. The measured suite run on the final commit, then merge and finalize.

## Evidence
- **Harness build baseline** (measuring host, S1 base commit `ac11adec`, `mise run suite-measure -- --harness-build ac11adec` from 8d54d765; stamped and judged, exit 0; an earlier unstamped reading is superseded):
  - stamp: commit ac11adec, changes clean, i5-7500, 4 threads, governor powersave, exclusive lock held
  - other CPU: 1.9 % before, 1.5 % during
  - dev cold: **5.363 s** (ceiling 10 s)
  - dev warm: **0.407 s** (ceiling 2 s)
  - release cold: **10.177 s** (ceiling 15 s)
- **Adds, Paths, Guards, Deletes:**
  - `tools/harness/src/sys.rs`: `signal_group`, `catch_signals` / `caught_signal` / `signal_exit` (HUP, INT, TERM -> `128 + n`), `isolate_child` (`process_group(0)` + `PR_SET_PDEATHSIG`), `try_wait_any`.
  - `tools/harness/src/layout.rs`: `Layout::from_env` (`MORK_ROOT`, `MORK_OUT`, `CARGO_TARGET_DIR`, `MORK_RUN_DIR`), binary/content paths, `WINE_ENV`/`WINE_PROGRAM`/`wine_path`, `DATA_SUFFIX`/`PLAYER_SUFFIX`; held to `scripts/{env,deploy,trial}.sh` by `tools/harness/tests/checkout.rs::the_harness_layout_agrees_with_env_deploy_and_trial` and `PILLARS.md` Agreements.
  - `tools/harness/src/process.rs`: `Supervisor` (orphan adoption, signal catching, descendant reaping on drop) and `Process` (owns process group, ends and reaps on drop/panic/signal, deadline waits, CR-stripped `wait_for_line`, log truncation before spawn).
  - `tools/harness/src/server.rs`: `Server::start`/`end`/`stop` (`listening` address, `sessions:` count check, temporary `-data` cleanup on drop) and `Player::join`.
  - `tools/harness/src/run/client_test.rs`: `harness run client-test <linux|asan|windows>` with `GUARD` (60 s) and `FULL_SERVER_GUARD` (180 s).
  - `mise-tasks/harness` (100755, no `depends = ["build"]`) and `scripts/env.sh`'s `harness` passing `MORK_OUT`, `CARGO_TARGET_DIR`, `MORK_RUN_DIR` with `MORK_ROOT`.
  - Deleted `scripts/client-test.sh` and `env.sh`'s `wine_path`; `wine_runner` and `variant_runner` stay in `scripts/env.sh`.
  - Folded `--harness-build` into `scripts/suite-measure.sh` (and deleted `scripts/harness-build-measure.sh`) for the lead's measuring-host baseline (`mise run suite-measure -- --harness-build ac11adec`), with stamp around the timed builds against the target worktree, void judgement via `harness judge` (no-budget measured mode), and HUP/INT/TERM cleanup traps exiting `128+n` unjudged; exercised end-to-end in `scripts/measure-test.sh` (quiet stamp, busy void, HUP/INT/TERM cleanup).
- **Unit and integration proofs (`cargo test -p mork-harness`):**
  - Line-wait and process-group unit tests (`tools/harness/src/process.rs`): `line_wait_finds_a_line_already_written_and_strips_cr`, `line_wait_finds_a_line_that_comes_late` (FIFO-gated), `line_wait_times_out_when_the_line_never_comes`, `line_wait_stops_at_once_when_the_process_ends_first_and_returns_the_log`, `spawn_logged_empties_a_stale_log_before_starting` (FIFO-gated), `process_escalates_to_sigkill_after_grace_on_drop`, `process_stop_ends_and_reaps_non_leader_group_member_ignoring_sigterm`, `process_stop_ends_surviving_group_member_after_leader_already_exited`, `process_retires_pgid_once_group_is_gone_and_stop_sends_no_signal`.
  - No-budget measured void judgement unit test (`tools/harness/src/verdict.rs`): `a_measured_run_without_a_single_budget_is_judged_for_void_conditions_alone`.
  - Server temp-data unit test (`tools/harness/src/server.rs`): `temporary_server_data_dir_has_data_suffix_and_is_removed_on_drop`.
  - Checkout layout test (`tools/harness/tests/checkout.rs`): `the_harness_layout_agrees_with_env_deploy_and_trial` (including `player_folder` suffix).
  - Supervisor integration tests (`tools/harness/tests/supervise.rs`): `a_signalled_supervised_run_leaves_nothing_running_exits_128_plus_n_and_writes_no_verdict` (HUP=129, INT=130, TERM=143, detached `setsid` grandchild reaped, no verdict, temp data removed) and `a_failed_server_start_says_why_with_its_log` (all 4 tests in `supervise.rs` pass in 0.14 s).
- **Check, analysis and suite (local unmeasured on build host, after second verify review fixes):**
  - `mise run check`: **10 s of 60 s** (pass).
  - `mise run analysis`: **16 s of 60 s** (c 7 s, shell 9 s; pass).
  - `mise run test` (whole suite: **107 s of 151 s**, pass, 1210 Rust tests):
    - `measurement glue`: **8 s** (including `suite-measure.sh --harness-build` quiet stamp, busy void, and HUP/INT/TERM cleanup).
    - `client linux`: **6 s**.
    - `client asan`: **7 s**.
- **`MORK_WINE=1` local runs (after `scripts/build.sh windows`):**
  - `MORK_WINE=1 mise run harness -- run client-test windows`: **12 s**, all 10 scenarios pass (including `ok: APPDATA named in more than ASCII`).
  - `scripts/unit-test.sh windows`: **2 s** (`1581 checks, 0 failed`).
  - `scripts/ui-test.sh windows`: **1 s** (`628 checks, 0 failed, 23 cases, 1017 ms`).
- **Repoints:** `rg --hidden -n "client-test\.sh|wine_path"` finds 0 hits outside this slice's plan/state and dated overarching review files (excluding `layout::wine_path`). Repointed `L-MVCDRJGC2CP2SOMY`, `L-S4C73MZL6PXGSMAZ`, `L-FKDX656PBBRZCNXK`, `L-2XJVQS2LZWAM7ALV`, and `slice/U-ZNOMEY6DKQTPHO2G-test-shape/DESIGN.md`; `dev-proc check` clean.
- Integration (lead): verify2 merge (carbon, 0 Must/Should); CI 49325282156 green (check 20 s, analysis 19 s, suite 104 s); measured suite on 4ce42c15 122 s of 151 s (others 2.4 % / 2.7 %), after a first run voided by the unrelated crowd-hunt flake B-ESKC5RMST2NMGDNH; merged tree check 7 s, analysis 11 s, suite 92 s, dev-proc check ok

## Harvest
- [x] perf: local unmeasured suite step times improved on the touched steps (`client linux` 9 s -> 6 s, `client asan` 10 s -> 6 s, `measurement glue` 12 s -> 8 s); `check` 10 s / 60 s, `analysis` 16 s / 60 s; measuring-host build baseline on `ac11adec` recorded in Evidence (stamped: dev cold 5.363 s / 10 s, dev warm 0.407 s / 2 s, release cold 10.177 s / 15 s, other CPU 1.5 % during); no performance regressions introduced; S9 counted `suite-measure` remains for the lead.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 implemented harness supervisor (`sys`, `layout`, `process`, `server`, `run::client_test`), `mise-tasks/harness`, checkout layout test, signal/start-failure integration tests (671850e9)
- 2026-12-14 switched callers (`test.sh`, `bundle-run.sh`, `measure-test.sh`), deleted `scripts/client-test.sh` and `env.sh`'s `wine_path`, repointed PILLARS/comments, added `scripts/harness-build-measure.sh`; check, analysis, test and `MORK_WINE=1` green (b615cb23)
- 2026-12-14 repointed `.work/` learnings and `slice/test-shape` DESIGN.md; `dev-proc check` clean
- 2026-12-14 addressed S1 review findings: folded `--harness-build` into `suite-measure.sh` (deleted `harness-build-measure.sh`), fixed full process-group reaping and post-unwind signal exit, replaced test sleeps with FIFOs and removed `< 5 s` wall bounds, shared `/proc` tree walk, fixed `run::dispatch` exit status and `checkout.rs`/`process.rs` test nits
- 2026-12-14 rebased onto main after S6 (`task/harness-run-table`, c494772f) and recorded measuring-host harness build baseline on `ac11adec`
- 2026-12-14 addressed second verify review findings (Must 1: stamp, void judgement and HUP/INT/TERM traps in `suite-measure.sh --harness-build` with `measure-test.sh` coverage; Must 2: `group_done` pgid retirement, `sys::group_alive` `== 0`, removed redundant `Server::drop` stop with `process.rs` unit test; marked `ac11adec` baseline to be retaken)
- 2026-12-14 phase execute → finalize
