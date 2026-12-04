---
phase: execute
parent: U-SRAXZKE7Q7EQXJKP
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - A Rust workspace builds the shared core as a static library with a cbindgen header generated at build time (not committed) and a server binary, from mise tasks, with output under /scratch/$USER/mork
  - 'The C client follows the boundary decision: it asks the core for its footprint, allocates the block, and drives the core through opaque handles and POD views, with no callbacks; a core panic aborts loudly with diagnostics'
  - The client and server talk over QUIC on loopback through the core's transport
  - 'The memory phases hold: a process block at start, a per-session block sized after the server announces capacities, freeze, disconnect, and rejoin with different capacities'
  - Integer-only worldgen output hashes identically on the Linux and Windows builds
  - The Windows client and server cross-build from Linux; the findings and the build tool are recorded as a decision
---

# slice/stack-spike

## Purpose
Prove the C/Rust stack seam before real code: a C + sokol client linking the Rust shared core through cbindgen, a Rust server over QUIC loopback, built from mise on Linux and cross-built for Windows. Throwaway code on branch spike/stack; only decisions and learnings return.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 owner (BR): the C build goes the zig cc route, one pinned toolchain for Linux and Windows; step 1 started on branch spike/stack
