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
Step 2: quinn transport in the core behind the boundary rules (its allocation named and measured as the static-allocation exception), the process and session memory phases with freeze and rejoin, a sokol window, and zig linking quinn's C deps (ring or aws-lc) for Windows

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 (spike/stack 6d78138): Rust core staticlib + cbindgen header + C client (zig cc) + server; core lives in the client's block with no heap after init; worldgen digest 0x28a0c6317c3fa990 identical on Linux client, server, ASan client and the Windows client and server under wine; panic demo aborts with message, location and a symbolised backtrace through C frames

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: rustc's windows-gnu target names mingw libs zig lacks; a linker wrapper drops them and adds -lunwind (also needed on Linux, since std wants _Unwind_* even with panic=abort)
- [ ] learning: zig cc links UBSan but not the ASan runtime; ASan builds use the system gcc
- [ ] learning: cbindgen 0.27 silently drops #[unsafe(no_mangle)] functions, so the core stays on edition 2021 until cbindgen is 0.28 or later

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 owner (BR): the C build goes the zig cc route, one pinned toolchain for Linux and Windows; step 1 started on branch spike/stack
- 2026-12-04 owner (BR): cbindgen is pinned through mise (latest 0.29.x), so the core can use Rust edition 2024; step 2 started (QUIC loopback, memory phases, sokol window, Windows under wine)
