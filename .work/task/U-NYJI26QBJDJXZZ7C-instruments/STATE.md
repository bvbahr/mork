---
phase: execute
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
