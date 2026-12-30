---
created: 2026-12-30
---

# B-HGZFMUDSAIBXUTBX Small faults of drawn ground: a pit's seam, slivers and narrow openings

## Why
Small faults in how natural ground is drawn, found in reviews before the new ground went to main (d8aeb9d69) and still so in the code on 2026-12-30:

1. **A seam in brightness in a dug pit.** The top row of a pit's wall, cut off by the ground's surface, takes no shade in its corners (`emit_clipped_face` gives every corner full light, `ao: 3`), and the whole faces under it do.
2. **A thin sliver can vanish.** Where a sliver's tip rounds away, the rest of its surface may go too, while a body still stands on it. By reading, no case made.
3. **A very narrow opening can close.** A corner added on a split face can round onto an edge, so that two surfaces share a line. The tests can't see it: `check_closed` (`core/src/world/mesh/tests/faceted.rs`) adds up each edge's directions, so two surfaces that meet in one line pass.

## Done-when
- 1: the cut-off faces of a dug pit have the corner shade of the whole ones, in a picture
- 2 and 3: `check_closed` counts the triangles at each edge, and what it then finds is mended or written down as too small to see

## Notes
- For 3, a face with depths (-10, 3, 1000) at (0,0), (4,0), (4,4) crosses at (3, 1/997), which rounds onto the edge at (3,0). The opposite face with (1000, -10, 3) at (0,-4), (0,0), (4,0) does the same from below.
- 1 goes well with shade where things meet the ground (B-OWPXBYD46VLIJD76, first step).
