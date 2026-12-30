---
created: 2026-12-29
---

# B-3Y7DB4BMY5KYBFGT Three faults in how ground is lit turn no test red

## Why
Three faults put into how ground and slopes are lit turn no test of core red. They were found on 2026-12-29 by planting faults while the mesh tests were made cheaper. The mesh, ground, cone and facet tests missed them before that work too; the rest of core was run on the new code only.

1. Ground light isn't softened at all: in `core/src/world/mesh/facets/ground_light.rs`, `find` returns `least` in place of `soft(…)`. `ground_is_lit_softly…` and `more_ground_is_lit_softly…` should catch it, but the "over 100 corners over the sim" that they ask for are met without any softening.
2. Light spreads past a shut gap between two columns: in the same file, `around`, `if lower & between == between` is always so. `ground_under_a_drop_is_not_lit_from_its_top` or `ground_behind_a_wall…` should catch it; their steps and walls are probably too high to reach the line.
3. A slope takes the light over it only, not the brighter of over and before: in `core/src/world/mesh/facets/shapes.rs`, `slope_light` is `open_light(over).or(open_light(before))`. `courses_of_one_slope_meet_in_one_light` or the module's corner tests should catch it.

The first undoes what D-SCEBTDIM2QP6WKIN chose the soft way for, the second is a leak of light, and the third draws a slope darker than it may be.

## Done-when
- Each of the three faults, put back alone, turns a test red, and the tests take under a second each

## Notes
- For the second a step of one or two voxels under a slab may do; not tried.
- Found by task/mesh-test-time. Seventeen of its faults were planted before and after, and the same tests went red.
