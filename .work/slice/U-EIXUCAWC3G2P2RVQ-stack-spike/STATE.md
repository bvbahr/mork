---
phase: finalize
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
Independent Opus review of the core boundary, threading and memory phases; then record the stack decision and finalize the slice

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 (spike/stack 6d78138): Rust core staticlib + cbindgen header + C client (zig cc) + server; core lives in the client's block with no heap after init; worldgen digest 0x28a0c6317c3fa990 identical on Linux client, server, ASan client and the Windows client and server under wine; panic demo aborts with message, location and a symbolised backtrace through C frames
- Step 2 (spike/stack 22ae017): C sokol client and Rust server over QUIC loopback (quinn, rustls+ring) through the core; phases process/handshake/session/frozen with core-owned allocations 0 after freeze over 709 pumps (runtime ~0.57 allocs/pump while the stream is busy, 0 when idle); rejoin with larger capacities gets a fresh session block (16960 B vs 69696 B); 200/200 digests verified per session; Windows client vs Windows and Linux servers under wine pass, digest 0x28a0c6317c3fa990 everywhere
- Criteria check: the Windows criterion is met under wine only; owner ruling: real Windows waits for CI (B-62X67LUUJ2HQHUJN). Findings and build tool recorded in D-25NNWIRHCCKJBMSL and D-2ALCNHCOIESHETD5
- Build times (this desktop): clean 19.1 s Linux / 26.4 s Windows; touch one C file 2.6 / 4.6 s; touch one core .rs 3.3 / 5.0 s; no-op 1.5 / 2.6 s; cargo test --release 26.8 s

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: zig linker wrapper -> L-RGHRHP44PSKKZEVW
- [x] learning: zig cc cannot link the ASan runtime -> folded into D-25NNWIRHCCKJBMSL
- [x] learning: cbindgen 0.27 dropping unsafe no_mangle functions -> obsolete, cbindgen is pinned 0.29.4 through mise
- [x] learning: wine rejects quinn's socket options -> L-2XJVQS2LZWAM7ALV
- [x] decision: the stack -> D-25NNWIRHCCKJBMSL (toolchain), D-2ALCNHCOIESHETD5 (networking), amendments to D-EXHBTKQYWWCHTYMC and D-WAITJHUJJGGWCIPM
- [x] backlog: worker writes into session blocks, content block, single-player server budget, allocation attribution, real Windows CI -> B-PLICD25XCQC7W5OI, B-ROC5CRF2MRSSRUMF, B-5PIZLSVGDH6XIX45, B-HFQL4VYHNZAJF3MU, B-62X67LUUJ2HQHUJN

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 owner (BR): the C build goes the zig cc route, one pinned toolchain for Linux and Windows; step 1 started on branch spike/stack
- 2026-12-04 owner (BR): cbindgen is pinned through mise (latest 0.29.x), so the core can use Rust edition 2024; step 2 started (QUIC loopback, memory phases, sokol window, Windows under wine)
- 2026-12-04 independent review of the core boundary: aliasing UB between API calls and workers, two use-after-free paths (disconnect on a full queue, shutdown timeout), unguarded misuse; the allocation claim holds but proves little; Windows proven only under wine; panic=abort doubles the dependency build. Report in boundary-review.md
- 2026-12-04 owner (BR): the C client stays; the seam's bug class is revisited if it persists. Real Windows is proven in CI, not in this slice
- 2026-12-04 phase execute → finalize
