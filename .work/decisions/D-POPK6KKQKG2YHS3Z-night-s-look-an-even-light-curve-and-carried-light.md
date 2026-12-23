---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you change how light is drawn on terrain or actors
  - you change carried lights or their cost on the GPU
  - a judged scene has many carried lights in view
refs:
  - client/src/sky.h#SKY_GLSL
  - client/src/terrain.c#TERRAIN_FS_CARRIED
  - core/src/content/view.rs#LightCurveContent
---

# D-POPK6KKQKG2YHS3Z Night's look: an even light curve, and carried light blended across voxel corners in the shader

## Context
By night beside a glowstick the old curve (falloff 0.8, floor 0.04) stepped about 0.035 of full brightness a voxel across the pool and then 0.24 to black, and carried light was flat over half of each voxel's square (task/night-tune). The owner picked look D on the night-tune sheet (2026-12-10). The blend was measured on the reference machine before shipping: seven carriers' terrain p99 went from 6.02 and 6.08 ms on main to 7.10 and 6.98 over two rounds, at its 7 ms budget or just over it; GPU from 12.03 to 12.80 and 12.93 against 14; one carrier cost nothing measurable.

## Decision
- The view settings' light exponent replaces falloff and floor: a level draws at its share of the brightest raised to the exponent, shipped at 2.2.
- A face of every voxel takes each corner of its square from the brightest of the four grid voxels in front around it and blends the corners. The light job packs a light's levels 4 bits each in blocks of 2x2x2 voxels, so the nine levels come from four words read a light; coarse faces keep their pooled cells.
- The blend ships as built in the shader, not as a corner grid of carried light: the owner chose ship-blend on the night-floor sheet (2026-12-10), without comment, against the lead's recommendation of the corner grid, and so accepted seven carriers' terrain at or just over its budget.

## Why
- Equal steps on screen down to black leave no cliff at a pool's edge.
- The corner blend is the mesh's own rule for sky and block light, so carried light is as smooth, and never below the voxel in front.
- Shipping the shader blend, as the sheet's ship-blend option put it: one carrier costs nothing measurable and GPU stays inside its budget, while a corner grid would read four values a light as main does and would win back main's terrain margin at about 244 KB more session block, 162 KB more on the GPU, changes to the light job, the actor shader and the tests, and a spill of up to a voxel at slab edges.

## Consequences
- The pool draws brighter than the sim, as the mesh's corners do: half a level to a level mid-square, up to two at a corner where light falls along both of the face's directions, and fades across one voxel the sim calls unlit.
- Dim levels draw darker than before (the moon under open sky 0.27 for 0.33 encoded), mid levels a little brighter.
- With nine reads a light, seven carriers in view left terrain no margin. The packed levels (task/corner-grid, 2026-12-23) took walkers' terrain p99 from a median of 7.07 to 5.79 ms on the reference machine with no pixel changed, at 17,388 bytes a light for 28,276. A grid of corner levels, the other way to four reads, was turned down by the owner on 2026-12-16 for how its light folds over an edge.
