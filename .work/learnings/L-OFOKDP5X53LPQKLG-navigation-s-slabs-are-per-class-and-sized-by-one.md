---
date: 2026-12-18
read_if:
  - you change nav sizing, a body class's costs, or the field queue or edge layout
refs:
  - server/src/nav/sizing.rs#NavSizing
  - server/src/nav/field.rs#FieldBuild
  - server/src/nav/graph.rs#Cell
---

# L-OFOKDP5X53LPQKLG Navigation's slabs are per class and sized by one description; the queue and edges are laid out for the worst case

## Observation
Navigation's memory is sized per body class from one sizing description, because classes differ in cell counts: each class has its own build slab beside its graphs and complete-field slots, and sizing counts the same figures allocation makes. The pool of complete fields is only a count there (`NavLimits.fields`); which goal holds a slot is the router's policy, and a field knows nothing of who asked.

Two layouts follow from bounding the worst case rather than the typical one. The queue is an intrusive linked list per cost bucket, in a ring one longer than the dearest edge (a straight or diagonal step plus a rise or a drop), so a field costs a few words a cell and is exact whatever the weights. An edge stores the target's rest layer and chunk-layer offset instead of a level index, and a cell that hangs over a ledge rests on the highest support under the box's footprint: the columns the box covers at that place, 2 x 2 for a corner-anchored body such as zombie_1 (`BodyClass::lattice`), not a fixed block of columns.

## Why it matters
A change to edge costs, a body class or the slot count moves the footprint through sizing alone, and a world past a bound is refused at load; touching a slab anywhere else breaks the accounting that the allocation test holds to the byte.
