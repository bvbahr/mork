---
phase: execute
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

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Measured on the build host (16 cores, load 21 to 48 from other agents, so wall times are noisy and CPU times are the
steadier figure), as `cargo test --workspace --no-run --timings` in a fresh target folder per variant, the build the
suite's nextest step makes; an edit is a real one-line function appended to `core/src/clock.rs` or `server/src/lib.rs`.

Baseline, main at 1724d092 (rustc 1.99.1):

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

- Line tables: kept. A third less CPU on every build, half the disk, no runtime effect; backtraces (the panic hook,
  `core/tests/crash_log.rs`) need only line tables, as release already has them.
- opt-level: the cold build's time is there, but D-RST3TMLDWCF77PJZ rests on the suite's runtime, so it is judged
  with the suite's time beside the build's, and is the owner's call.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 baseline and five variants measured; dev builds keep line tables only
