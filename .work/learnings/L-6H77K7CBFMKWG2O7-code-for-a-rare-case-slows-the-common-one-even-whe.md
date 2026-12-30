---
date: 2026-12-28
read_if:
  - you add a rare case to a hot loop or function
refs:
  - core/src/movement/facets/cells.rs#voxel_pieces
---

# L-6H77K7CBFMKWG2O7 Code for a rare case slows the common one even where it never runs, until it is a function of its own

## Observation
A mask for marked cells, added to the gathering of faceted ground, made untouched ground 7 % slower though none of the new code ran there. It went away when the walk over a marked cell's voxels became a function of its own that is never inlined.

## Why it matters
Code for a rare case can slow the common one by where the compiler puts it, so "it doesn't run here" isn't "it costs nothing here". Time the untouched case too, and move the rare case out of the hot function before looking for anything cleverer.
