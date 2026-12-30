---
created: 2026-12-30
---

# B-HGZFMUDSAIBXUTBX Small faults of drawn ground: far buildings, a pit's seam, slivers and narrow openings

## Why
Small faults in how natural ground and what stands on it are drawn, found in reviews before the new ground went to main (d8aeb9d69) and still so in the code on 2026-12-30:

1. **Far buildings can flicker against the ground.** Far off, the ground is coarser than near by while a building keeps its near surface (D-CBKJF3XGFVBKONXB), so a wall's foot or a floor can lie in one plane with the ground beside it. The coarse cubes that did it more often are gone. By reading; nobody has reported seeing it.
2. **A seam in brightness in a dug pit.** The top row of a pit's wall, cut off by the ground's surface, takes no shade in its corners (`emit_clipped_face` gives every corner full light, `ao: 3`), and the whole faces under it do.
3. **A thin sliver can vanish.** Where a sliver's tip rounds away, the rest of its surface may go too, while a body still stands on it. By reading, no case made.
4. **A very narrow opening can close.** A corner added on a split face can round onto an edge, so that two surfaces share a line. The tests can't see it: `check_closed` (`core/src/world/mesh/tests/faceted.rs`) adds up each edge's directions, so two surfaces that meet in one line pass.

## Done-when
- 1: a building over a slope, drawn far off while the camera moves, shows no flicker in pictures, or its cause is mended
- 2: the cut-off faces of a dug pit have the corner shade of the whole ones, in a picture
- 3 and 4: `check_closed` counts the triangles at each edge, and what it then finds is mended or written down as too small to see

## Notes
- For 4, a face with depths (-10, 3, 1000) at (0,0), (4,0), (4,4) crosses at (3, 1/997), which rounds onto the edge at (3,0). The opposite face with (1000, -10, 3) at (0,-4), (0,0), (4,0) does the same from below.
- 2 goes well with shade where things meet the ground (B-OWPXBYD46VLIJD76, first step).
