---
created: 2026-12-04
---

# B-A5F2GN3MT54BPDXG Per-worker rings, per-slot cancel and un-want, once a client can drop a chunk

## Why
TODO: the need or problem, and who has it.

## Notes
The world slice keeps one mutex-and-condvar job queue and only a session-wide cancel, a departure from D-AHGQ7ATNXARUGNTS's per-worker rings; jobs of 60 to 1000 us on rob1 are far from contending. A refused chunk also stays in the client's window for good. When the client can un-want or reprioritise chunks, add per-slot cancel, an un-want message, and rings if a measurement shows the queue contending.
