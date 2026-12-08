---
created: 2026-12-08
---

# B-FMGTQWKH6ASSAKX3 Perf: shrink a seat's 2.86 MB, mostly its lane

## Why
A seat costs 2.86 MB of the server block (rob1, slice identity), most of it the seat's lane; with capacity.players seats it is most of the block and grows with every seat content allows.

## Notes
perf. Size from server/src/lane.rs#bytes. Find which of the lane's rings dominates and whether it can be sized from what a seat needs at once, not the worst case of each queue.
