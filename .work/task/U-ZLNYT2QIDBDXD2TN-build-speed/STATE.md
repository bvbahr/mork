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
