---
phase: finalize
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
- `scripts/lint-c.sh <rules|analysis>`: one file, one required mode; `rules` runs banned functions, approved headers, `scripts/header.sh`, per-TU `gcc -Wall -Wextra -Wpedantic -Werror -fsyntax-only` and `clang-tidy --checks=-clang-analyzer-*` in one largest-first parallel pool (resolving pipx's Python `clang-tidy` wrapper once), and the `MORK_NODISCARD` negative control; `analysis` runs full `clang-tidy` (`.clang-tidy` as configured) and `gcc -fanalyzer` over every TU; both modes run `scripts/deps.sh` and guard that `$include_dir/mork_core.h` is non-empty.
- `scripts/lint-shell.sh <rules|analysis>`: `rules` enforces one shell (`bash`, `set -euo pipefail`, `shopt -s inherit_errexit`) and git's recorded mode (`100755` script vs `100644` library vs `mise-tasks/prerequisites.tsv`); `analysis` runs `shellcheck -x --source-path=SCRIPTDIR` against the real checkout in `min(2 * nproc, files)` batches weighted by each file's own bytes plus the unique `100644` libraries it transitively sources, with non-empty and full-coverage guards and `nproc`-wide `wait -n`.
- `scripts/check.sh`, `mise-tasks/check`: prepares `deps.sh` and cold-only third-party Rust check artifacts (`rust_deps_cold` → `check_rust_deps`), then runs Rust format, client-library clippy, workspace clippy, `actionlint`, `wall-check.sh`, TypeScript/impure/JavaScript checks, `lint-c.sh rules`, and `lint-shell.sh rules` in series under `CHECK_BUDGET_SECONDS`.
- `scripts/analysis.sh`, `mise-tasks/analysis`, `mise.toml`, `.github/workflows/ci.yml`, `tools/harness/tests/checkout.rs`: standalone budgeted `analysis` task (`ANALYSIS_BUDGET_SECONDS = "60"`) preparing `deps.sh` and `header.sh` and running `lint-c.sh analysis` and `lint-shell.sh analysis`, wired into CI's `linux` job between `Check` and `Test`, with `checkout.rs#ci_runs_the_gates_and_names_executable_tasks` asserting `check` → `analysis` → `test` order.
- `scripts/budget.sh`, `scripts/measure-test.sh`, `scripts/first-person.sh`: remove `together` and its lane tests after the controlled serial gate stays well under 50 s (keeping `kill_tree` in `scripts/env.sh` for `bundle-run.sh`), and drop the stray `. frames.sh` from `scripts/first-person.sh`.
- `scripts/wall-check.sh`, `scripts/wall-check-test.sh`: fast paths in `strip()` and `scan()`, skip `scan()` for whole test files, and test cases exercising each fast path and its guards.
- `PILLARS.md`, `AGENTS.md`: update Static analysis, Agreements, and CI description for the check/analysis split (the `D-BICKFKUA46XDTJ2L` supersede is harvested for the lead to record on main at finalize).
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
Stage 1 merged and every criterion holds: finalize, harvesting stage 3 and the budget tightening as backlog items, then start harness step 2 (B-TFJJWMMNKLCORSTS).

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
- **Stage 1 `together` deletion gate (serial `mise run check`, workspace-only `cargo clean -p ...` before each run):**
  - Run 1 (unpinned; `uptime` before `load average: 2.55, 1.16, 1.50`, after `2.28, 1.17, 1.50`): **16 s of 60 s** (fmt 1, capi-lib 5, clippy 8, actionlint 0, wall 0, content 1, impure 0, js 0, c rules 1, shell rules 0; CPU `42.661+4.941` s).
  - Run 2 (unpinned; `uptime` before `2.28, 1.17, 1.50`, after `2.13, 1.21, 1.50`): **16 s of 60 s** (fmt 1, capi-lib 5, clippy 7, actionlint 0, wall 1, content 0, impure 0, js 1, c rules 1, shell rules 0; CPU `42.886+4.672` s).
  - Run 3 (pinned `taskset -c 0,1,2,8,9,10`; `uptime` before `2.13, 1.21, 1.50`, after `2.37, 1.33, 1.53`): **17 s of 60 s** (fmt 1, capi-lib 5, clippy 8, actionlint 0, wall 1, content 0, impure 0, js 0, c rules 2, shell rules 0; CPU `44.555+3.614` s).
  - Verdict: every run stayed well under 50 s (max 17 s even pinned to 1/3 of the host), so `budget.sh#together` and its `measure-test.sh` lane tests are removed.
- **Stage 1 planted faults (each reverted after verification):**
  1. Two-hop variable removed from `scripts/budget.sh` (`budget_answer` read by `scripts/frame.sh` via `scripts/frames.sh`): `mise run check` passed (exit 0), `mise run analysis` failed (exit 1, `SC2154: budget_answer is referenced but not assigned`).
  2. `SC2086` (`echo $run_dir`) in `scripts/action.sh`: `mise run check` passed (exit 0), `mise run analysis` failed (exit 1, `SC2086`).
  3. `scripts/action.sh` indexed as `100644`: `mise run check` failed at `shell rules` (exit 1, `lint-shell: scripts/action.sh is a library (100644) whose first line is not # shellcheck shell=bash; a script is 100755`).
  4. `bugprone-suspicious-semicolon` in `client/src/core_digest.c`: `mise run check` failed at `c rules` (exit 1, `bugprone-suspicious-semicolon,-warnings-as-errors`).
  5. Null dereference in `client/src/core_digest.c` (`int *p = 0; if (!p) return *p != 0;`): `mise run check` passed (exit 0), `mise run analysis` failed (exit 1, `clang-analyzer-core.NullDereference,-warnings-as-errors`).
  6. Same null dereference under gcc `-fanalyzer`: `mise run check` passed (exit 0), `mise run analysis` failed (exit 1, `-Werror=analyzer-null-dereference`).
  7. Wrong argument type (`mork_core_check_digest("bad")`) in `client/src/core_digest.c`: `mise run check` failed at `c rules` (exit 1, `-Wint-conversion` from `-fsyntax-only` and `clang-tidy`).
  8. `#[repr(C)]` field `unheld_carrier` renamed in `core/src/replica/check.rs` with `client/src/window_main.c` untouched: `mise run check` failed at `c rules` (exit 1, `MorkLightCheck has no member named unheld_carrier` at `window_main.c:857`).
  9. Banned function `gets` in `client/src/core_digest.c`: `mise run check` failed at `c rules` (exit 1, `lint-c: gets is banned (client/banned-functions.txt)`).
- **Stage 1 standalone analysis & header guard:** after `rm -f "$MORK_OUT/include/mork_core.h"`, direct `scripts/lint-c.sh analysis` failed (exit 1, `lint-c: .../mork_core.h is missing or empty; run scripts/header.sh first`), and `mise run analysis` passed in **11 s of 60 s** (`prepare third-party sources` 0 s, `prepare core header` 0 s, `c analysis` 4 s, `shell analysis` 7 s).
- **Stage 1 tip verification (`fe70109e`):** `mise run check` **4 s of 60 s** (warm: fmt 1, capi-lib 0, clippy 0, actionlint 0, wall 1, content 0, impure 0, js 1, c rules 1, shell rules 0); `mise run analysis` **11 s of 60 s** (c analysis 5, shell analysis 6); `mise run test` **92 s of 151 s** (unmeasured on build host; `measurement glue` 8 s, `wall check` 1 s, all 1176 Rust tests + doc tests + client/unit/ui/window/asan passed); `dev-proc check` `ok (1 root)`.
- Stage 1 CI 49292074491 on f3dc7a0f: all three jobs passed; check 20 s (was 33–35 s), analysis 19 s of 60, suite 106 s. Probe CI 49292185449 with a planted null dereference: Check passed, Analysis failed (clang-analyzer-core.NullDereference and gcc -Wanalyzer-null-dereference), Test skipped; probe branch deleted.
- Stage 1 reviews: carbon review fix first (0 Must, 3 Should, 2 Nit), all fixed in 478f4f32; carbon verify merge, no findings. Measured suite-measure 478f4f32: 114 s of 151 s, other CPU 3.0 % before and 2.9 % during (counts).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: Structural — the check holds the lints whose cost follows the change and the cheap whole-tree rules; the path-sensitive and whole-program analyses (`shellcheck -x`, `clang-tidy`'s path analyzer, `gcc -fanalyzer`) run once per CI run, between the check and the tests, under a budget of their own (`ANALYSIS_BUDGET_SECONDS`). Consequences carry stage 0's durable halves (cold third-party fetches and cold-only Rust dependency warm-ups in `prepare`, both clippy steps in series). refs: `scripts/check.sh`, `scripts/analysis.sh`, `scripts/lint-c.sh`, `scripts/lint-shell.sh`, `mise.toml`, `.github/workflows/ci.yml`, `tools/harness/tests/checkout.rs`.
- [x] decision: Supersede `D-BICKFKUA46XDTJ2L` (structural) — one shell (bash, failing on a failed pipeline head or command substitution) for all scripts, with git's recorded mode distinguishing scripts from sourced libraries, mode-and-opening rules enforced in check on every commit and whole-tree shellcheck run in CI's analysis step (and locally on demand); why: a failing pipeline head or command substitution fails the script like any other failing command, git's recorded mode catches a lost exec bit loudly at check instead of silently guarding nothing, bash is on every host, runner and bundle target mork runs on, and splitting whole-tree shellcheck into CI analysis keeps full coverage at the CI gate without charging its whole-tree cost to every commit. refs: `scripts/lint-shell.sh`, `scripts/check.sh`, `scripts/analysis.sh`.
- [x] decision: Amend `D-SW75FPCZYXXXX77O`'s consequences to name the DESIGN.md §4.1 trigger — move the check and analysis runners into `tools/harness` if the check needs scheduling again or a pass cache is wanted.
- [x] backlog: Tighten `ANALYSIS_BUDGET_SECONDS` from 60 s to about 45 s once 15–20 CI runs cover the slowest runner class (owner Q2, `analysis-budget=sixty-now-tighten-later`).
- [x] backlog: Performance work — stage 3 of check-speed: move `scripts/wall-check.sh` (and `wall-check-test.sh`) and `scripts/header.sh`'s naming checks into `tools/harness`, with `prepare "build harness"` in `check.sh` and `analysis.sh` exporting `MORK_HARNESS`.
- [x] backlog: Update `B-TFJJWMMNKLCORSTS` (harness step 2) to fold in the env.sh/frames.sh split's measured pool (17.6 CPU-s of shell-library re-analysis in `lint-shell.sh`).
- [x] perf: done (stage 0) — moved cold `deps.sh` fetches and cold-only third-party Rust `cargo check` warm-ups (`rust_deps_cold`) into `prepare`, resolved pipx's `clang-tidy` wrapper once and unified C lints into one largest-first pool, batched `shellcheck -x` by transitive library weight, and added `wall-check.sh` awk fast paths; done (stage 1) — split whole-tree path-sensitive analyses (`clang-analyzer-*`, `gcc -fanalyzer`, `shellcheck -x`, ~45.7 CPU-s) into CI's budgeted `analysis` step while keeping per-commit lints and cheap whole-tree rules in serial `check.sh` (16–17 s local on clean workspace, even pinned to 1/3 of host) and deleted `together` after passing the 50 s gate; not done — kept the two `mork-core` clippy feature selections in series (for shipped-library coverage under one Cargo target lock), did not simplify C functions slow under `clang-analyzer-*` (no speed reason once path analysis sits in CI `analysis`), and did not add a pass cache before `D-SW75FPCZYXXXX77O`'s trigger; gaps left — shell-library re-analysis in `analysis` (17.6 CPU-s, folded into harness step 2 `B-TFJJWMMNKLCORSTS`), `wall-check.sh` / `header.sh` parsing (filed as stage 3 performance backlog candidate above), and tightening `ANALYSIS_BUDGET_SECONDS` once 15–20 CI runs cover the slowest runner class (filed as backlog candidate above).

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
- 2026-12-14 implemented stage 1 (`rules`/`analysis` modes in `lint-c.sh` and `lint-shell.sh`, `scripts/analysis.sh` + `mise-tasks/analysis`, `ANALYSIS_BUDGET_SECONDS = 60`, CI Analysis step + `checkout.rs` order assertion, removed `together` after 16/16/17 s gate runs, dropped stray `frames.sh` from `first-person.sh`), updated `PILLARS.md` and `AGENTS.md`, and superseded `D-BICKFKUA46XDTJ2L` with `D-OARFJPWX5OTAIRXP`
- 2026-12-14 verified all 9 planted faults, standalone `mise run analysis` after deleting `mork_core.h` (11 s), `mise run check` (4 s warm), `mise run analysis` (11 s), `mise run test` (92 s, all 1176 Rust tests + client/unit/ui/window/asan), and `dev-proc check` ok
- 2026-12-14 stage 1 review fixes: removed stale `budget.sh's lanes` reference from `scripts/env.sh#kill_tree`, restored `D-BICKFKUA46XDTJ2L` and removed `D-OARFJPWX5OTAIRXP` off the branch (harvested the supersede for finalize on main), fixed Harvest prefixes/items and restored stage 0 + stage 1 done/not-done/gaps in `perf:`, trimmed `weighted shellcheck -x` to `shellcheck in analysis` in `PILLARS.md`, and reaped `by_size` process substitution with `wait "$!"` in `scripts/lint-c.sh`; verified `mise run check` (6 s of 60 s), `mise run analysis` (11 s of 60 s), `dev-proc check` ok
- 2026-12-14 phase execute → finalize
