---
created: 2026-12-30
---

# B-UCYMP5UD2WHPNTYJ The rule that splits a cell of ground into six pieces is written once

## Why
Which six pieces a cell of natural ground falls into, and which piece a point on a border belongs to, stands three times in the core: `FIRST` and `NEXT` in `core/src/world/ground.rs`, `core/src/movement/facets/depth.rs` and `core/src/world/mesh/facets.rs`. They agree today. A change to one and not the others would let what is drawn, walked on and sampled as blocks part, which the one ground was made to end (D-BBQJOQ6UQIO44Q34). No test would name the copy that was missed. Found by review 101 (101:3).

## Done-when
- The split and the side a border belongs to are defined once in the core, and all three read it; the arithmetic of each may stay its own
- A reckoning of its own in the tests, not the shared one, is held against it
- The body's step, the mesh job and the making of a chunk take no longer than before

## Notes
TODO
