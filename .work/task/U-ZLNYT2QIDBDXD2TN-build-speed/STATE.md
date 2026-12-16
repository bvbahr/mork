---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - A cold and an incremental (one-line core edit) build of the Rust workspace are measured on the build host, before and after, with cargo --timings
  - Each lever tried (dev opt-level, linker, codegen backend, caching) has its measured effect recorded in Evidence, kept or rejected with the reason
  - Kept changes pass the suite, and any change to D-RST3TMLDWCF77PJZ or D-25NNWIRHCCKJBMSL goes to the owner first
---

# task/build-speed

## Purpose
The owner finds the Rust build heavy enough to weigh leaving Rust for Nim. Measuring where the time goes and pulling
Rust's own levers answers that more cheaply than a rewrite of the core and server (owner, 2026-12-16).

## Scope
In: the Rust workspace's dev and test builds on the build host: Cargo profiles, the host linker for Rust's own test
binaries, the codegen backend, compiler caching.
Out: the C client's build, the Windows cross-build's toolchain, release builds, a change of language; splitting
mork-core's crate, deferred by the owner to B-VSGIVGFTQQNB42VU (2026-12-16).

## Context & constraints
- D-RST3TMLDWCF77PJZ (structural) keeps mork-core and mork-server at opt-level 2 in dev, because unoptimised ticks
  starved the suite's servers; a change there is weighed against the suite, and goes to the owner.
- D-25NNWIRHCCKJBMSL (structural) links C binaries through zig cc and a wrapper; a linker change for Rust's own test
  binaries must leave that path alone.
- Build output lives under MORK_BUILD, keyed per checkout, so a worktree's cold build is a true cold build.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on the branch and a review of the line-tables change, then merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Measured on the build host (16 cores, load 18 to 68 from other agents, so wall times are noisy and CPU times move
with load too; each row's load is in its run's summary), as `cargo test --workspace --no-run --timings` in a fresh target folder per variant, the build the
suite's nextest step makes; an edit is a real one-line function appended to `core/src/clock.rs` or `server/src/lib.rs`.

Baseline, main's code at 41cae965 (rustc 1.99.1):

| build | wall | CPU |
|---|---|---|
| cold | 117 s | 750 s |
| core edit | 10.0 s | 46 s |
| server edit | 3.2 s | 15 s |

- Cold: mork-core's unit-test binary (`lib (test)`, opt-level 2) takes 88 s from 23 s in, and is the critical path; the
  dependencies are done by 23 s.
- Core edit: mork-core's test lib 8.6 s, then capi and server and their test binaries.
- Test binaries are already linked by rust-lld (`.comment`: LLD 23.1.1), stable's default on x86_64 Linux.

Variants, as cargo `--config` overrides on the same commit (wall / CPU):

| variant | cold | core edit | server edit | target |
|---|---|---|---|---|
| baseline | 117 s / 750 s | 10.0 s / 46 s | 3.2 s / 15 s | 6.7 G |
| dev `debug = "line-tables-only"` | 94 s / 549 s | 9 s / 30 s | 2.2 s / 9 s | 3.5 G |
| core, server opt-level 1 | 131 s / 577 s | 9–12 s / 43–49 s | 4 s / 12 s | 6.2 G |
| opt-level 1 and line tables | 68 s / 410 s | 4 s / 29 s | 1.0 s / 7 s | 3.2 G |
| core, server opt-level 0 | 32 s / 246 s | 5 s / 48 s | 1.6 s / 14 s | 6.0 G |

- Line tables: kept. Half the disk; CPU 27 % less cold (at load 40 against the baseline's 33) and 35 to 40 % less on
  an edit (at load 44 to 49 against 40 to 48), so a busier host, which raises CPU time, did not make the gain; no
  runtime effect; backtraces (the panic hook, `core/tests/crash_log.rs`) need only line tables, as release has.
- opt-level: the cold build's time is there, but D-RST3TMLDWCF77PJZ rests on the suite's runtime, so it is judged
  with the suite's time beside the build's, and is the owner's call.
- sccache (`RUSTC_WRAPPER`, a fresh cache, then a second fresh target folder): 0 % Rust hits of 144, as each
  target folder's path differs; both ran on the line-tables commit, and their cold builds' gain over the line-tables
  run (54 s / 411 s and 50 s / 393 s against 94 s / 549 s) came from a quieter host (load 18 and 25 against 40).
  Rejected: the dependencies are done 23 s into a cold build, before
  mork-core starts, which bounds any cache's gain, and per-checkout target folders defeat it as configured.
- Linker: not tried; rust-lld already links the test binaries, so mold or wild would replace a fast linker.
- Cranelift: not tried; it needs a nightly toolchain, and would leave mork-core, the critical path, on LLVM at
  opt-level 2 or give up the speed D-RST3TMLDWCF77PJZ keeps.
- Measured suite on the measuring host (other load 0.5 %), the owner's `MORK_SUITE_HOST` set 2026-12-16:
  5e56c83e (opt-level 2, line tables) passed, the suite 114 s of its 151 s budget, the Rust tests 331 test-seconds.
  20086ce5 (opt-level 1 in mork-core and mork-server, `exp/build-speed-opt1`, not for merge) failed: night's
  `every_client_sees_the_glowstick_wielded_and_night_hunt` aborted on "the client joined before night, at tick 150",
  the Rust tests took 630 test-seconds, and `world viewer` (65.4 s against 12.7 s, target 19.8) and `world crowd`
  (53.7 s against 30.0 s, target 42) went over their pinned targets. One run each; opt-level 1 rejected on the
  doubled test time alone, with the abort as a sign of what D-RST3TMLDWCF77PJZ guards against; that decision stands.
  The second run's builds reused the first's warm folder, so its build times are not compared.
- CPU time moves with the host's load too (549 s at load 40, 411 s at load 18 for the same line-tables build), so
  comparisons here hold only for large differences.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: stable Rust links x86_64 Linux binaries with rust-lld by default, so the linker is no cheap lever (inferred, not measured) → folded into L-FBDGKHULZJHTMU7T
- [x] learning: mork-core's unit-test binary at opt-level 2 is the cold build's critical path (88 s of 117 s with full debug info) → L-FBDGKHULZJHTMU7T
- [x] backlog: a shared compiler cache for dependencies across worktrees, if new worktrees' cold builds matter → B-36ITW6JEK5YXML4B
- [x] learning: in one measured run, opt-level 1 in mork-core and mork-server doubled the Rust tests' time and aborted night's join-before-night, so opt-level 2 is the floor D-RST3TMLDWCF77PJZ keeps → L-RKKO2JQ3ORCVZRN6
- [x] process: the build host had no MORK_SUITE_HOST and no CLAUDE.local.md naming the measuring host; the owner set it on 2026-12-16 → nothing further: the setting is the host's, in its own mise config
- [x] perf: done: dev builds keep line tables (cold test build 117 s to 94 s, edits 10 s to 9 s, disk halved, test time unchanged); not done: mork-core's split (B-VSGIVGFTQQNB42VU), a shared dependency cache (B-36ITW6JEK5YXML4B); no gap left unrecorded

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 baseline and five variants measured; dev builds keep line tables only
- 2026-12-16 measured suites on the measuring host: opt-level 1 rejected; review addressed
- 2026-12-16 phase execute → finalize
