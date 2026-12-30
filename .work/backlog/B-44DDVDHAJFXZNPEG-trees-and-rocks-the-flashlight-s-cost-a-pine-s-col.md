---
created: 2026-12-30
---

# B-44DDVDHAJFXZNPEG Trees and rocks: the flashlight's cost, a pine's colour far off, the aim line's foot, outlines untested

## Why
Left from the building of trees and rocks, which are on main since d8aeb9d69 (2026-12-30). None of it held that merge up:

1. **A flashlight costs a wood 1.6 ms of GPU time.** `gpu-plants` takes 2.55 ms at p99 by night in its beam and 0.97 by day (reference machine, `trial-new-ground-wood-night-lit`, 45e275f1a). Every pixel works out by itself whether the beam reaches it.
2. **A pine's far form is much darker than its near one,** so each pine changes colour at 26 m (`PLANTS_FAR_BEYOND_M`, `client/src/plants_scene.h`).
3. **The pale line round a plant aimed at stops some 10 cm above the ground.** It is the plant drawn again 0.30 m behind itself, which at the foot is under the ground.
4. **No test holds the outline that placing uses to the shape that is drawn.** `PlantShape::envelope` (`core/src/world/plants/mod.rs`) and the meshes of `tools/plants/gen.mjs` are two sources, so a wider branch would go through a wall while every test passes.

## Done-when
- 1: the beam on plants is worked out by the part and not by the pixel, or a trial shows that this saves nothing
- 2: a pine looks the same colour on both sides of 26 m, in pictures
- 3: the line reaches the ground, or the owner is content with it
- 4: a test or the generator refuses a mesh, near or far form, that leaves its shape's envelope

## Notes
- 1: first try what the figures do, one walk from the lamp to each part.
- 2 goes with the dry colours that come with the new light (D-VXNGHFJ6V2PGBVJN, task/air-and-sun).
- 3: pushing the corners less at the foot moved the line's end by a pixel or two. A push for each pixel would follow the ground, but gives up the early rejection of hidden pixels for eight lit copies of the plant.
- A third form for the middle distance was planned and never built. The wood holds its budgets without it.
