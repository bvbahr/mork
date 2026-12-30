---
status: accepted
importance: structural
date: 2026-12-30
read_if:
  - you change how the terrain mesher makes quads, or want fewer of them
  - single pixels of sky show on the terrain
  - you add a block shape that is drawn from afar
refs:
  - core/src/world/mesh/facets/joined.rs#Joiner
  - core/src/world/mesh/tests/faceted/from_afar.rs#no_edge_passes_a_corner_at_any_pair_of_levels
supersedes:
  - D-OOURY6SFPK5UVMSN
---

# D-CBKJF3XGFVBKONXB Built faces are joined from afar, their edges split at every corner that lies on them

## Context
Until now every face was a quad of its own, near and far (D-OOURY6SFPK5UVMSN), because joined faces had left single pixels of sky on the terrain: a corner of one face lay amid another's edge, and the rasteriser snapped the two apart. Far buildings were cubes of 1 and 2 m instead, which turned a slanted roof into steps and closed its holes.

## Decision
Near by, and on natural ground everywhere, a face stays a quad of its own. What is built is drawn from afar as the near mesh's own surface, its faces joined, and an edge is split at every corner that lies on it: inside a chunk, at every half metre along a chunk's border, and alike on all four sides of a post.

## Why
- The splits take the cause away and not the sight of it: no corner lies amid another's edge, within a chunk, across a border or between levels, and a shared corner is the same whole numbers on both sides.
- A house keeps its shape. One rule serves roofs, gables and holes, so breaking a block looks the same from 60 m as from 10.
- Unjoined, a house's near surface would be about twice the quads.

## Consequences
- Natural facets, and block faces that the ground cuts, are the same near and far. Two things are left out from afar on purpose: ladders, and thin panels such as a door's leaf. Nothing behind a panel is left out for it. So a new shape need not look the same from afar, but what it leaves out has to be chosen and tested.
- It costs more than the cubes did: the terrain's GPU time is 0.2 to 0.4 ms higher at the mean in the town's street, and 0.4 to 0.6 ms with the slate house at every place, on the reference machine (2026-12-30).
- Faces join only where their light lies in one plane, so lamps and corners' shade cost faces. A count under even light is a least one.
- Whatever draws a new shape from afar has to give its corners to the same split, or the pixels of sky come back.
- The near mesh still has a corner amid an edge at glass, ladders, grilles and lamps set in a hillside, as before.
