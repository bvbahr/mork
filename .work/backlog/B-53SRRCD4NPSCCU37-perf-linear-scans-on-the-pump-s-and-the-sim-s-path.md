---
created: 2026-12-08
---

# B-53SRRCD4NPSCCU37 (perf) Linear scans on the pump's and the sim's paths: farthest_outside, free_answer, next_deliverable

## Why
core/src/replica.rs#farthest_outside walks every place the session holds whenever the held volume is full and the view moves, and server/src/lane.rs#free_answer and #next_deliverable walk a client's answer slots at each claim and each send; each grows with the view or the slots, and the sim's per-claim work multiplies by every answer a tick starts (L-5CVFCGR2T44F2Q76).

## Notes
perf. Measure each on rob1 at the shipped view and capacities before changing them; a free list for the answer slots and an order kept as answers are dispatched are the likely shapes.
