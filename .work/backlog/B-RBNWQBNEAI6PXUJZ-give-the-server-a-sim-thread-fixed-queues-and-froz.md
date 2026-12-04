---
created: 2026-12-04
priority: '1'
---

# B-RBNWQBNEAI6PXUJZ Give the server a sim thread, fixed queues and frozen pools

## Why
perf. The server's tick runs as a tokio task on the two-thread network runtime and allocates per client per tick; static allocation, workers and tick-ordered input are decided only for the client, and no counting allocator exists in the workspace though D-PSG42SGCEEZ762OS relies on one. Slice 6 puts the sim in this loop. Review F2 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md); folds in B-YXHSNPXZ2VLA4RNC.

## Notes
A decision before slice 6: the sim on its own thread at a fixed tick, fixed queues to the net runtime, inputs ordered at tick boundaries, pools sized at start and frozen, the counting-allocator test in the real workspace.
- Absorbs B-YXHSNPXZ2VLA4RNC: the tick sends to every client under the ticker lock, so joins and stats reads wait on the slowest send.
