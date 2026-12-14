# check-speed plan (U-ZKIHKPRSIUMY22VY)

This plan incorporates both reviews (`/opt/coding/share/mork/agent-herder/mork.check-speed-plan-review.01M9T514Z9K5M4BMG54YX0BMCN.9.md` and `/opt/coding/share/mork/agent-herder/mork.check-speed-plan-rereview.01M9T61T51HT3175S46A7KZ8A6.6.md`).

Unless noted otherwise, every figure was measured on gpc21 (i7-11700KF, 8 cores and 16 threads) and is given in CPU-s (user+sys).
Measurement logs live under `/scratch/agent1/mork/U-ZKIHKPRSIUMY22VY-plan/`.
Note that `CARGO_TARGET_DIR` exported before `mise x` is overridden by `mise.toml`; only `mise x -- env CARGO_TARGET_DIR=… cargo …` reaches a chosen target dir.

## 1. Breakdown

The rows below are for the warm third-party deps and cold workspace crates that CI has on a rust-cache hit.

| Part | CPU-s | Shape | Evidence |
|---|---:|---|---|
| workspace clippy | 25.1 (sum of 56 units) | critical path 7.35 s (`mork-core` check-test 7.19 s) | `target/cargo-timings/cargo-timing-20261214T013301964Z-*.html` (`clippy-bench.sh 4 ws-only timings`) |
| client-library clippy | 6.2 | one core: `mork-core` without test-hooks 5.53 + `mork-capi` 0.59 | `…013310439Z-*.html` (`clippy-bench.sh 4 lib-only timings`) |
| C: clang-tidy | 20.7 | `clang-analyzer-*` is 18.8 of it; 10 files make up 17.2 | `c-perfile.txt` (`c-bench.sh <worktree>`) |
| C: gcc -fanalyzer | 8.0 | the analyzer is 5.7 of it | `c-perfile.txt` |
| shell: shellcheck -x, one process per file | 20.5 | without `-x` 2.9, so **17.6 is re-analysis of the sourced libraries** | `sc-bench.log`, `sc-perfile.txt` (`sc-bench.sh`, quiet host, load 0.9) |
| tail | 4.2 | fmt 0.90, actionlint 0.18, wall-check 0.78, content tsc 0.24, impure 0.16, js 0.98 + 0.96 | `tail-steps.log` |
| **total** | **84.7** | | |

- **Cold third-party deps** add **~31 CPU-s**, and today that time falls inside the timed clippy steps. In `verify-check-then-clippy.log`, on a fresh target dir:
  - `cargo check --workspace --all-targets` took 49.6 CPU-s, against 23.1 for the same selection's clippy once deps were warm;
  - `cargo check -p mork-capi --lib --features heap-counts` took 6.85, against 4.4.
- **Critical path of lane_rust (local, one core):** 0.9 + 6.2 + 7.35 + 4.2 = **18.7 s**.
- **CI run 49190195784 (9V74):** both lanes took 41 s (`ci-49190195784-linux.log`). 84.7 CPU-s in 41 s means CI's 4 vCPUs are worth about **2.1 gpc21 cores**. That figure is inferred, and the vCPU topology on CI is **unmeasured**.

## 2. Cut 1: check third-party deps in `prepare`, only when they are cold

### Verification

`verify-check-then-clippy.log` ran both `cargo check -v` selections followed by both `cargo clippy -v` selections on a fresh target dir. The two clippy runs built **0 third-party units** (every non-`mork-` crate was `Fresh`) and rebuilt every workspace unit (`clippy-driver` is hashed into workspace members only). So clippy reuses check's dependency artifacts and never its workspace artifacts.

### Mechanism

- `prepare` runs the two `cargo check` selections **only when the target dir is cold for third-party check artifacts** (`scripts/check.sh#rust_deps_cold`).
- The probe looks in `$cargo_dir/debug/deps` for non-empty check-only `.rmeta` files (no matching `.rlib` of the same stem), requiring one per selection so neither 0-byte workspace test `.rmeta`s nor a single-selection partial check fools it, and handling a missing `deps` directory cleanly under `set -euo pipefail`.
  A check-mode unit leaves only an `.rmeta`, while `cargo build` and nextest leave both `.rmeta` and `.rlib`. So a target dir warmed only by `mise run build` or `mise run test` still counts as cold for clippy's purposes.
- **When it fires:** on an empty target folder (fresh clone, CI cache eviction, or runner-image toolchain rollout changing `rust-cache`'s key) or one populated only by `build`/`test`.
- **When it does not fire:** on a warm target dir (every local pre-commit after the first, and every CI `rust-cache` hit), and on incremental `Cargo.lock`/`Cargo.toml` changes (where `Swatinem/rust-cache`'s restore-key fallback and existing local target dirs retain prior check-only `.rmeta`s, so only the lockfile diff is checked inside the budget).
- **No workspace work leaves the budget.** The workspace units that `prepare`'s `cargo check` also builds (~20 CPU-s, about 10 s of CI wall, on cold runs only) are never read by clippy. Clippy re-checks every workspace unit inside the timed budget, so the timed lint work is identical to a warm run.
- Both `cargo check` and `cargo clippy` share one argument array per selection in `scripts/check.sh`, so the two cannot drift.
- Rejected:
  - `cargo check -p <dep>`: wrong features under resolver 3.
  - An unconditional `cargo check`: about 31 CPU-s wasted on every warm run and every pre-commit.
- **Saving:** about −31 CPU-s, roughly −15 s at 9V74 speed, on cold runs only.

## 3. Cut 2: shellcheck in weighted batches

Simulated on the measured per-file costs (`sc-weights.txt` → `sc-chunk-sim.txt`).

| 4 workers | makespan (s) | CPU-s |
|---|---:|---:|
| now: one process per file, largest first | 5.24 | 20.37 |
| 4 chunks by own bytes | **6.69** (regresses) | 18.84 |
| 4 chunks by own + library bytes | 4.88 | 18.84 |
| **8 chunks (2×nproc) by own + library bytes** | **4.80** | **18.92** |
| 8 chunks by measured cost | 4.73 | 18.92 |

With 16 workers, 32 weighted chunks give 1.52 s against 1.47 s now, which is neutral.

- **Saving:** −1.45 CPU-s, about −0.7 s on CI.
- **Why weighted batches (`scripts/lint-shell.sh`):**
  - Weighing only by own bytes treats large libraries that source nothing as heavy and skews the chunks worse than one process per file. Every file (script or library) therefore weighs its own bytes plus the bytes of the **unique** `100644` libraries it transitively sources via `.` or `source`.
  - Using `min(2 × nproc, file count)` batches dealt heaviest-first to the lightest batch cuts ~90% of process startups while keeping work-stealing across `nproc` workers when the Rust lane contends for vCPUs.
  - Non-empty batch and full-coverage guards ensure `shellcheck` is never invoked with zero files and every tracked shell file is linted once.

## 4. Dropped

- **gcc `-S`:** skips only `as`, under 0.1 s on CI.
- **A second target dir for the lib clippy:** stays cold on CI.
- **Stubs, `--extended-analysis=false`, dropping an analyzer:** each loses coverage.
- **GHC RTS tuning:** disabled in the shellcheck binary.

## 5. Verification & CI cold run

- Planted faults for Cut 1 (clippy warning on a warm target dir, plus cold/warm probe transitions) and Cut 2 (shellcheck error in scripts and libraries, plus `OMP_NUM_THREADS=200` empty-batch guard), each confirmed failing and reverted.
- Bounded `mise run check`, `mise run test`, and `dev-proc check`.
- Cold CI run via a temporary branch-only `prefix-key: v0-rust-check-speed-cold` and `save-if: false` commit on the `linux` job's `rust-cache` step (dropped before the warm merge-tip CI run so `main`'s cache is never touched).
- Counted `mise run suite-measure` before merge (`AGENTS.md`, "Adding a test", item 5).

## 6. Projection and the owner question

Projected CI times. Runner ratios are from the pre-task runs in `STATE.md`: the slowest runner is 1.15–1.4× a 9V74.

| | now (branch) | with cuts 1+2 |
|---|---:|---:|
| 9V74, warm deps | 41 s | ~40 s |
| 9V74, cold deps | ~56 s | ~40 s |
| slowest runner, warm | 47–57 s | 46–56 s |
| slowest runner, cold | over 60 (62–66 s seen on main) | 46–56 s |

Cuts 1 and 2 end the cold-cache overruns and leave the slowest runner at about 51 s, give or take 5 s.
The large remaining pool is the 17.6 CPU-s of shell-library re-analysis, about 8 s on CI. Next comes clang's path search in a few functions (`ui_tree.c` `build_window` 2.8 s, `build_toggle` 1.2 s).

**Owner question.** Does a check at about 51 s on the slowest runner (cold or warm, after cuts 1–2) close this task, with the structural options filed as backlog? Or is one of them needed now?
- (a) Split `env.sh` and `frames.sh` so that each script sources only what it uses. Up to about −8 s on CI; unmeasured.
- (b) Simplify the C functions where clang's analyzer spends its time.

**Recommendation:** land cuts 1 and 2 now, close the task on ~51 s, and file (a) as backlog with its measured pool, before (b).

## 7. Open, unmeasured

- The CI cold and warm runs with the cuts.
- CI vCPU topology (`lscpu` in a step).
- The actual saving of option (a).
