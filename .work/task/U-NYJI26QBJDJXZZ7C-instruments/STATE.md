---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The windowed client reports GPU time per frame from timer queries and CPU time per named system scope, as percentiles with their precision bound stated
  - Resident memory at each block freeze, wall time from launch to first frame and from connect to playable are reported by the client
  - A counting allocator in the workspace lets a test assert zero heap growth across steady ticks, and the server's steady tick is tested with it (failing cases are recorded as backlog, not hidden)
  - One standing frame scenario runs on rob1 through deploy, names its render path, and carries the stamp
  - B-QOFKQFYNQF2MXYAF and B-HCCBSYAHGOLNOGEA are folded in, and D-CBCY4M2MH23FPM7A's instruments sentence is true
---

# task/instruments

## Purpose
The client and server measure every budget D-CBCY4M2MH23FPM7A names, stamped, before slice 3 is judged on GPU time

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-JUPNBGEG5QL32I2A Instruments for the budgets before the first slice judged on them

### Why
perf. D-CBCY4M2MH23FPM7A names GPU time stamps, frame counters, resident memory and launch and connect times as the foundation's instruments; only the tick and bandwidth counters exist. Slice 3 is the first judged on GPU time. Review F3 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md).

### Notes
A task before slice 3 closes: GPU timer queries, per-system CPU scopes, RSS, launch and connect marks, the counting allocator (shared with the server item), B-QOFKQFYNQF2MXYAF and B-HCCBSYAH, and one standing rob1 frame scenario, all stamped (D-RD4M4XKIL3AKTVZI). Then correct D-CBCY4M2MH23FPM7A's sentence.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Merged as 2f9f99e (065f81e..4b71cb5): GPU timer ring, thread-CPU scopes in the process block, memory and wall marks, counting allocator and server allocation test, standing frame scenario with render-path stamp, fail-closed gates. Two Opus reviews: 15 findings, all fixed or accepted; verification: merge. Main after merge: check 3 s, test 20 s (after cleaning a stale mork-assets artifact, B-Y4FBBL5DY2JOV4WV). rob1 frame run stamped 4b71cb5671 clean, radeonsi, window on X :0: gpu p99 94 us; frame thread-CPU p99 371 us; draw 279 us; server tick p99 20 us; frame interval p50 16.6-16.9 ms at 60.02 Hz; process block 373,760 B, session 2,297,920 B, resident 94 MB; launch to first frame 4268 ms (over 3 s: GPU wake, owner's call on the instruments sheet); connect to playable 74.7 ms; peak send 61 kbit/s. Allocation: live bytes flat over three spans; quinn and World::tick allocations backlogged. B-QOFKQFYNQF2MXYAF folded in except CI timeouts, which stay B-4HIJHV7WGT2HHLLC; B-HCCBSYAHGOLNOGEA folded in; D-CBCY4M2MH23FPM7A's instruments sentence rewritten to what exists.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-NBONQOCRU2UWE2FN a drawing measurement runs on a real awake display, thread-CPU scopes, render path named
- [x] learning: L-QJRSJPSAI3AV32QW rob1's Radeon wake; L-BPTSVAKYFEEHHH7C Mesa's vsync wait, llvmpipe's first query, DPMS
- [x] backlog: B-QT3VLXEBVDOZI5X5 quinn receive allocations (perf), B-KW4EBVR2F5X5OMTY World::tick wire buffer (perf), B-PYQWHCN7EXOY4HQR launch marks and the GPU wake (perf), B-RFY5V7LOMCFXGAT7 tighten the instruments' tests, B-Y4FBBL5DY2JOV4WV stale cross-worktree test artifact
- [x] backlog: Windows: the D3D11 timer and thread-CPU clock unproven on real Windows, noted on B-SIW5V72F2LDQBZB5
- [x] process: a measurement on a real display judges the frame interval, not the display's state; now in D-NBONQOCRU2UWE2FN
- [x] perf: every budget now has an instrument and all measured are under budget except launch to first frame (4.27 s against 3 s, the GPU's wake; B-PYQWHCN7EXOY4HQR with the owner's call pending); not done: no optimisation, no Windows run; gaps: the two server allocations and the launch marks, all backlogged as perf; the frame scenario draws only text, so its GPU number grows as slices add drawing

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
