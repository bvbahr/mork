---
created: 2026-12-05
---

# B-KNPYPSBAFAV4TXTJ Give the shipped client room beyond its window, so a step back fetches nothing

## Why
A player who steps back and forth across a chunk border makes the client fetch and mesh a slab of chunks each time, because the shipped session has room for 43 chunks beyond the window's 2197 and none for columns beyond its 225.

## Notes
perf. Measured on rob1: six steps of the shipped view let go 1014 chunks, a slab of 169 a step. The room beyond the window is the hysteresis (the look-from decision); sizing it belongs with the slots and pages derived from the view (B-WJXZDGOVFF6R4WDU, slice 7). A vertical step swaps a slab too, which a walk over hills does often.
