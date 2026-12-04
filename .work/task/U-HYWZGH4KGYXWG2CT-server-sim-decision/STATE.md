---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - An accepted decision names the server's threads and their roles, the queues between them and their bounds, when inputs are ordered, and how its memory is sized and frozen, consistent with D-VJ4AJBXXRDPTBKNA and the world slice's server
  - It says what the world slice's server must change, as backlog marked perf where it is, and the ticker-lock problem is resolved by it
---

# task/server-sim-decision

## Purpose
One decision on the server's threads, queues, input ordering and memory, so slice 6 puts the sim into a loop built for it

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-RBNWQBNEAI6PXUJZ Give the server a sim thread, fixed queues and frozen pools

### Why
perf. The server's tick runs as a tokio task on the two-thread network runtime and allocates per client per tick; static allocation, workers and tick-ordered input are decided only for the client, and no counting allocator exists in the workspace though D-PSG42SGCEEZ762OS relies on one. Slice 6 puts the sim in this loop. Review F2 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md); folds in B-YXHSNPXZ2VLA4RNC.

### Notes
A decision before slice 6: the sim on its own thread at a fixed tick, fixed queues to the net runtime, inputs ordered at tick boundaries, pools sized at start and frozen, the counting-allocator test in the real workspace.
- Absorbs B-YXHSNPXZ2VLA4RNC: the tick sends to every client under the ticker lock, so joins and stats reads wait on the slowest send.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- D-NQZOY45L24TQMRQ7 recorded (Opus draft read against server/src and the client workers); amended D-PSG42SGCEEZ762OS (decision and test sentence), D-VJ4AJBXXRDPTBKNA, D-CBCY4M2MH23FPM7A and D-2ALCNHCOIESHETD5; the world server's changes are backlog, the ticker lock resolved by the outboxes. Sizes stay functions of player count and view distance, both on the owner's whole-picture sheet.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-NQZOY45L24TQMRQ7 the server's sim thread, queues and frozen block
- [x] backlog: B-MUUEVTDCI6YLCOR6 reshape the world server (perf), B-TNUSO73AGY5D2FU2 sim-resident pool (perf), B-7YKVF46JR7RUJEPJ bound tokio's and quinn's heap (perf)
- [x] perf: a design task with no code; every performance consequence is one of the three backlog items above, all marked perf

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
