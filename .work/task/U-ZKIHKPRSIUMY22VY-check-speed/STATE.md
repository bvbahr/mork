---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - CI's linux check runs well inside its 60 s budget on a cold cache, its step times shown before and after from CI logs
  - every lint the check ran still runs on every CI run, with the same coverage
  - shellcheck -x, clang's path analyzer and gcc -fanalyzer run once per CI run in a budgeted Analysis step (60 s), not in the per-commit check
---

# task/check-speed

## Purpose
Keep CI's check inside its 60 s budget on a cold runner by making it faster, not by raising the budget

## Scope
In:
- `scripts/check.sh`: prepare `deps.sh` outside the timed budget, and prepare third-party Rust check artifacts (`rust_deps_cold` → `check_rust_deps`) when cold (empty or build/test-only target dir, sharing the two selection argument arrays with clippy); run lints in two balanced lanes (`lane_rust` running Rust format, client-library clippy, workspace clippy, and the short tail checks beside `lane_other` running C analysis and shell analysis) via `budget.sh`'s `together`.
- `scripts/budget.sh`, `scripts/env.sh`, `scripts/bundle-run.sh`, `scripts/measure-test.sh`: `together` lane runner with `HUP`/`INT`/`TERM` traps installed before spawning lanes, shared `kill_tree` in `env.sh`, and lane tests with an atomic PID file and empty-PID guard.
- `scripts/lint-c.sh`: resolve pipx's Python `clang-tidy` wrapper to its native binary once; run `clang-tidy` and `gcc -fanalyzer` in one shared parallel pool sorted largest-file-first, asserting the sorted list matches the source list and holding per-job output as `lint-shell.sh` does.
- `scripts/lint-shell.sh`: run `shellcheck -x --source-path=SCRIPTDIR` against the real checkout in `min(2 * nproc, files)` batches weighted by each file's own bytes plus the unique `100644` libraries it transitively sources, with non-empty and full-coverage guards, `nproc`-wide `wait -n`, and reports printed in batch order.
- `scripts/wall-check.sh`, `scripts/wall-check-test.sh`: fast paths in `strip()` and `scan()`, skip `scan()` for whole test files, and test cases exercising each fast path and its guards.
Out: raising `CHECK_BUDGET_SECONDS` (owner-only); dropping or weakening any lint; changing CI's cache configuration.

## Context & constraints
- `D-4DCUEZRCVRYPM5K4` and `D-SC4FSQVV67QKFLLA`: make work cheaper rather than raising the 60 s budget; setup/fetches before the lints do not count against the budget (`prepare`).
- `D-EO3FNQ5PABCIKKM3`: budget arithmetic stays in the harness; `budget.sh` holds the step runner.
- Every lint must keep the same coverage (both `cargo clippy --workspace --all-targets` with test features and `cargo clippy -p mork-capi --lib --features heap-counts` without test features, every C file under both `clang-tidy` and `gcc -fanalyzer`, every shell file under `shellcheck -x`, `wall-check.sh`, `actionlint`, TypeScript and JavaScript checks).

### Origin
Promoted from backlog: B-3OA7FRZQU4YB2RAN The check's two clippy steps run one after the other

### Why
Clippy over the workspace and clippy over the client's library take 12 s and 6 s of the check on CI's linux runner,
in series.

### Notes
- From task/check-headroom (U-DVOIX5QMA7GGPK6P): both take cargo's build lock, so running them side by side gains
  little unless the second reuses the first's artifacts. Not measured.
- Pull rule: start it when the check's budget is at risk again.


## Next
Stage 1 per DESIGN.md §5 (owner's answers below): neon codes it on task/check-speed from main, then carbon reviews. Stage 3 (wall-check and header naming into tools/harness) follows; harness step 2 (B-TFJJWMMNKLCORSTS) runs next once stage 1 merges.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Owner on sheet 2026-12-14-check-speed (11:58Z): split-now, not close at ~51 s. Comment: shellcheck once per PR/merge is enough; is shell the proper place for these checks, re-think the implementation.
- **Stage 0 on CI:** cold-cache run `49282447714` (prefix-key changed, `rust-cache` "No cache found"): `rust dependencies` 21 s in prepare, check 35 s of 60 s, suite 104 s; Windows jobs passed, Linux cancelled after Test by a later dispatch on the branch. Warm run `49284709459` on `86c8d695`: check 33 s of 60 s, suite 104 s, linux/windows/windows-run passed.
- **Stage 0 measured:** `suite-measure 86c8d695`: 117 s of 151 s, other processes 2.5 % (counts).
- **Stage 0 reviews:** carbon cuts review fix-first (should: `rust_deps_cold` post-condition, reaped process substitutions and regex escaping), then verify `merge` with no findings.
- **Before (CI logs, 17 runs):** Both overruns (`49177733069` attempt 1: 62 s; `49174716362` attempt 1: 61 s) had 100 % cache hits (mise, `Swatinem/rust-cache` `full match: true`, `actor-fixtures`, `third-party`). The 38–40 s → 61–62 s swing came from GitHub runner CPU heterogeneity (~1.6× across all CPU-bound steps: fast `Intel Xeon 6975P-C` / `AMD EPYC 9V45` at 38–41 s, slower `AMD EPYC 9V74` / `Intel Xeon Platinum 8573C` at 44–53 s, and slowest runners at 61–62 s), while a cold `third-party` cache (`49131005174`, `49161575610`) added ~3 s of git fetches inside timed `c analysis`:
  - `49177733069` a1 (slowest runner, all caches hit): 62 s — fmt 2, clippy 13, capi-lib 6, c 22, shell 13, actionlint 0, wall 5, tsc 0, impure 0, js 1
  - `49174716362` a1 (slowest runner, all caches hit): 61 s — fmt 1, clippy 13, capi-lib 6, c 22, shell 13, actionlint 0, wall 4, tsc 0, impure 0, js 2
  - `49127515045` (Xeon Platinum 8573C, `build rust tests` 108 s, all caches hit): 53 s — fmt 1, clippy 11, capi-lib 6, c 19, shell 11, actionlint 0, wall 3, tsc 0, impure 1, js 1
  - `49045163189` (Xeon Platinum 8573C, `build rust tests` 107 s, all caches hit): 51 s — fmt 1, clippy 10, capi-lib 6, c 18, shell 11, actionlint 0, wall 3, tsc 1, impure 0, js 1
  - `49136596652` (Xeon Platinum 8573C, `build rust tests` 107 s, all caches hit): 49 s — fmt 1, clippy 10, capi-lib 6, c 17, shell 11, actionlint 0, wall 3, tsc 0, impure 0, js 1
  - `49161575610` (Xeon Platinum 8573C, cold `third-party`): 46 s — fmt 1, clippy 9, capi-lib 5, c 18 (3 s fetch), shell 9, actionlint 0, wall 3, tsc 0, impure 0, js 1
  - `49131005174` (Xeon 6975P-C, cold `third-party`, `rust-cache` fallback): 41 s — fmt 1, clippy 8, capi-lib 5, c 15 (3 s fetch), shell 8, actionlint 0, wall 3, tsc 0, impure 0, js 1
  - `49177733069` a2 (fast runner, all caches hit): 40 s — fmt 0, clippy 10, capi-lib 5, c 13, shell 8, actionlint 0, wall 3, tsc 0, impure 0, js 1
  - `49175829486` (EPYC 9V45, `build rust tests` 83 s, all caches hit): 40 s — fmt 1, clippy 9, capi-lib 4, c 13, shell 10, actionlint 0, wall 2, tsc 0, impure 0, js 1
  - `49174716362` a2 (Xeon 6975P-C, all caches hit): 39 s — fmt 1, clippy 8, capi-lib 5, c 13, shell 8, actionlint 0, wall 3, tsc 0, impure 0, js 1
  - `49178999610` (Xeon 6975P-C, all caches hit): 38 s — fmt 1, clippy 9, capi-lib 4, c 12, shell 8, actionlint 0, wall 3, tsc 0, impure 0, js 1
- **Cause breakdown (4-core local profile, clean workspace artifacts):**
  - `rust clippy, the client's library` runs single-threaded because `mork-core` is re-checked without `test-hooks`, leaving other cores idle; both clippy steps stay in series under one Cargo target lock because they check `mork-core` with different feature sets.
  - `c analysis` invoked pipx's Python `clang-tidy` wrapper once per C source and ran `clang-tidy` then `gcc -fanalyzer` in two alphabetical barriers, putting the largest sources at the tail of both.
  - `wall check` ran character-by-character awk loops on every line, including whole-line comments, plain lines, and `scan()` on whole test files.
  - `shell analysis` runs `shellcheck -x` against the real sourced libraries; replacing libraries with generated awk stubs dropped `SC2154`/`SC2034`/`SC2119` coverage, so `lint-shell.sh` keeps real `shellcheck -x` in transitive-library-weighted batches and `check.sh` moves the short tail steps onto `lane_rust` so `lane_other` runs only C and shell analysis.
  - Running four lanes in parallel (the WIP split) oversubscribed 4 cores; two balanced lanes (`lane_rust` + `lane_other`) overlap single-core work without heavy oversubscription.
- **After (CI runs):**
  - Run `49190195784` (commit `33a7c3d7`, rebalanced two lanes with real `shellcheck -x`; `AMD EPYC 9V74 80-Core Processor`, `build rust tests` 91 s, all caches hit, workspace crates fresh as `Swatinem/rust-cache` clears them): `prepare third-party sources` 0 s, **`lints` 41 s of 60 s** (`lane_rust` 41 s: fmt 1, capi-lib 11, clippy 23, actionlint 0, wall 3, tsc 0, impure 0, js 3; `lane_other` 41 s: c 21, shell 20); `linux` (12m13s), `windows` (4m1s), and `windows-run` (7s) all passed (suite 135 s of 151 s, `measurement glue` 5 s vs 4–5 s on recent main CI runs and 10 s on the measuring host, `wall check` 0 s). Both lanes finished evenly at 41 s, leaving 19 s headroom on an `AMD EPYC 9V74` runner with 100 % native `shellcheck -x` coverage.
  - Earlier cold-`third-party` proof: run `49182535573` (before rebalancing; `AMD EPYC 9V45`) confirmed `prepare third-party sources` absorbed a 4 s cold git fetch outside the 60 s budget.
- **Local verification (`1f1e0583`, cuts review fixes):** `mise run check` 13 s of 60 s (warm target dir, `rust dependencies` skipped: fmt 1, capi-lib 0, clippy 1, actionlint 0, wall 1, tsc 0, impure 0, js 1 beside c 4, shell 9); `mise run test` 93 s of 151 s (unmeasured on build host; `measurement glue` 5 s, `wall check` 0 s; all 1176 Rust tests + doc tests + client/unit/ui/window/asan passed); `dev-proc check` ok (1 root).
- **Local verification (`f37523ac`, Cuts 1+2):** `mise run check` 20 s of 60 s (22 s wall; warm target dir, `rust dependencies` skipped: fmt 1, capi-lib 8, clippy 9, actionlint 0, wall 1, tsc 0, impure 0, js 1 beside c 5, shell 8); `mise run test` 91 s of 151 s (187 s wall unmeasured on build host; `measurement glue` 8 s, `wall check` 0 s; all 1176 Rust tests + doc tests + client/unit/ui/window/asan passed); `dev-proc check` ok (1 root).
- **Earlier local verification (`33a7c3d7`):** `mise run check` 54 s of 60 s (rebuilding rebased workspace crates: fmt 2, capi-lib 25, clippy 23, actionlint 0, wall 1, tsc 0, impure 1, js 2 beside c 12, shell 15); `mise run test` passed (184 s unmeasured on loaded build host; `measurement glue` 15 s, `wall check` 1 s; all 1107 Rust tests + doc tests + client/unit/ui/window/asan passed); `dp check` ok (1 root).
- **Coverage verification:**
  - `scripts/wall-check-test.sh` passes, and every new/existing fast path and guard in `scripts/wall-check.sh` (`nested == 0`, `closing == ""`, whole-line `//`, plain-line, trailing-`//` with `["']` and `/*` guards and comment stripping, and `scan()`'s `!region` guard and bracketless non-test line) was individually broken and confirmed to fail `scripts/wall-check-test.sh` before restoring.
  - Planted `clang-tidy` (`bugprone-suspicious-semicolon`) and `gcc -fanalyzer` (`-Werror=analyzer-null-dereference`) faults in `client/src/core_digest.c` both failed `scripts/lint-c.sh` (exit 1) and were reverted.
  - Planted shell faults against real `shellcheck -x` in `scripts/action.sh` (`SC2154` unbound, `SC2154` `$us`, `SC2034` unused, `SC1091`, `SC2086`), `scripts/header.sh` (`SC2154` on stub-masked `$name`, `SC2034` on stub-masked `i`, `SC2119` on `display_needed`), and library `scripts/budget.sh` (`SC2086`) all failed `scripts/lint-shell.sh` (exit 1) and were reverted.
  - `scripts/measure-test.sh` passes including the `together` lane tests with atomic PID creation and empty-PID guard.
  - Cut 1 (`scripts/check.sh`): on a fresh `CARGO_TARGET_DIR`, `prepare` ran `rust dependencies` (18 s) and timed `lints` finished in 24 s of 60 s (`capi-lib` 13 s, `clippy` 8 s); on the immediate warm re-run `rust dependencies` was skipped and `lints` finished in 13 s of 60 s (`capi-lib` 0 s, `clippy` 0 s). A planted `clippy::eq_op` warning in `core/src/lib.rs` on the warm target dir failed `mise run check` (exit 1) and was reverted. Temporarily breaking `rust_deps_cold` to require 3 files failed `mise run check` (exit 1) with `check: rust_deps_cold stayed true after check_rust_deps; update rust_deps_cold`, and was reverted.
  - Cut 2 (`scripts/lint-shell.sh`): passed under default `nproc`, `OMP_NUM_THREADS=4`, and `OMP_NUM_THREADS=200` (empty-batch guard); planted `SC2154` in `scripts/action.sh` and `SC2086` in library `scripts/budget.sh` both failed `scripts/lint-shell.sh` (exit 1) and were reverted. A planted `exit 2` in `awk`'s `BEGIN` block failed `scripts/lint-shell.sh` (exit 2) via `wait "$!"`, and was reverted.
- Owner on sheet 2026-12-14-check-speed-design: analyzers-placement=ci-only, analysis-budget=sixty-now-tighten-later, check-implementation=shell-steps-rust-parsers, harness-step-2-timing=next-after-stage-1, stage-1-home=this-unit (all recommended).
- Stage 1 CI 49292074491 on f3dc7a0f: all three jobs passed; check 20 s (was 33–35 s), analysis 19 s of 60, suite 106 s. Probe CI 49292185449 with a planted null dereference: Check passed, Analysis failed (clang-analyzer-core.NullDereference and gcc -Wanalyzer-null-dereference), Test skipped; probe branch deleted.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: Check runs its lints in two balanced lanes (`budget.sh#together`) with third-party fetches and cold-only Rust dependency checks (`rust_deps_cold`) in `prepare`, keeping real `shellcheck -x` in transitive-library-weighted batches (`scripts/lint-shell.sh`) and keeping the two clippy steps in series inside `lane_rust` — why: CI's overruns came from cold third-party Rust dependency checks (~31 CPU-s) plus runner CPU heterogeneity on serial work that left cores idle (single-core client-library clippy, alphabetical C analysis barriers) and per-file wrapper/process startup overhead; warming third-party check artifacts in `prepare` only when cold avoids penalizing warm runs while keeping 100 % of workspace clippy inside the budget, two balanced lanes overlap single-core work without oversubscribing 4-core runners, and weighted shellcheck batches cut ~90 % of process startups while keeping full `shellcheck -x` coverage (closing origin `B-3OA7FRZQU4YB2RAN`). refs: `scripts/check.sh`, `scripts/budget.sh#together`, `scripts/lint-c.sh`, `scripts/lint-shell.sh`, `scripts/wall-check.sh`.
- [ ] backlog: Split `scripts/env.sh` and `scripts/frames.sh` so each script sources only what it uses (measured pool: 17.6 CPU-s of shell-library re-analysis in `lint-shell.sh`, ~8 s on CI) if further check headroom is needed beyond ~51 s on the slowest runner.
- [ ] perf: cut check CPU work (`lint-c.sh` native `clang-tidy` + single largest-first pool; `lint-shell.sh` transitive-library-weighted batches; `wall-check.sh` awk fast-paths), moved cold `deps.sh` fetches and cold-only third-party Rust `cargo check` (`rust_deps_cold`) into `prepare`, and overlapped Rust + short checks against C + shell analysis in two balanced lanes (`budget.sh#together`); remaining pools are shell-library re-analysis (17.6 CPU-s, ~8 s on CI, filed as backlog candidate above), `clang-analyzer-*` symbolic execution on C sources (18.8 CPU-s), and checking `mork-core` in series under two feature sets for shipped-library coverage (closing `B-3OA7FRZQU4YB2RAN`).

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 measured 17 CI runs; found 61–62 s overruns were warm-cache slow-runner variance plus idle cores and per-step overhead; optimized `lint-c.sh`, `wall-check.sh`, and `check.sh` (2 lanes + `prepare deps.sh`)
- 2026-12-14 review fix pass: removed `lint-shell.sh` library stubs (keeping largest-first real `shellcheck -x`), moved short tail steps onto `lane_rust`, fixed `together_run` trap order + `HUP`, atomic pid + empty-pid guard in `measure-test.sh`, added fast-path tests in `wall-check-test.sh`, asserted sorted lengths in `lint-c.sh`/`lint-shell.sh`, drained copied counts from `STATE.md`, rebased onto `main` (`fabd568c`)
- 2026-12-14 branch CI run 49190195784 (`33a7c3d7`, AMD EPYC 9V74) passed in 41 s of 60 s (lane_rust 41 s, lane_other 41 s; suite 135 s of 151 s, measurement glue 5 s); local check 54 s, test passed, dp check ok
- 2026-12-14 rebased onto main, added PLAN.md, implemented Cut 1 (cold-only `prepare "rust dependencies"` in `scripts/check.sh`, verified cold/warm paths and planted clippy warning)
- 2026-12-14 implemented Cut 2 (transitive-library-weighted `min(2*nproc, files)` shellcheck batches in `scripts/lint-shell.sh`, verified `OMP_NUM_THREADS=200` and planted shellcheck faults)
- 2026-12-14 local verification passed: `mise run check` 20 s of 60 s (22 s wall), `mise run test` 91 s of 151 s (187 s wall, 1176 Rust tests + all client/unit/ui/window/asan), `dev-proc check` ok
- 2026-12-14 dropped TEMP cold-cache commit, fixed cuts review findings (`check_rust_deps` post-condition, `wait "$!"` reaping and full regex escaping + quoted associative-array subscripts + why-comment in `lint-shell.sh`, `STATE.md` drift); verified both fail-first probes, `mise run check` 13 s of 60 s, `mise run test` 93 s of 151 s (1176 Rust tests + all client/unit/ui/window/asan), `dev-proc check` ok
