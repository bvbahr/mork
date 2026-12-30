---
created: 2026-12-28
---

# B-PAWJ5FXGNFK4BY7V A carried light on natural ground costs terrain a millisecond

## Why
Light under a carried lamp that is never darker than the sim costs terrain more of the GPU than the plan had for it (reference machine, against the parent): 0.27 ms with one glowstick on an open slope and 1.76 to 1.78 with ten in one spot. The lead raised the limit for ten from 1.5 ms to 2.0 to take it. Terrain has 7 ms.

What is left is reads of light, not registers: the stage has as many as the parent's. By a rough model on level ground a pixel with ten sticks about it reads the light of 7.1 of them, at about 0.25 ms a light.

## Done-when
- Ten glowsticks on the open slope cost terrain at least 0.3 ms less, with the light unchanged, or it is written down why it can't be had

## Notes
- Found by U-7V2OKNSWCIXDXU2T. The rule is `ground_level` and the loop `carried_light` in client/src/terrain.c, its mirror and its sweeps in core/src/world/mesh/tests.rs; the prices are in D-SCEBTDIM2QP6WKIN.
- To try first: work out the hues of the sky and of the blocks' light only once a carried light is in reach of the pixel. Now every pixel asks for them as soon as anybody in view carries one. With a flashlight alone the same slip cost the porch 0.59 ms.
- Then the likely mend: go through the lights nearest first, so that the bound passes more of them over. The same model gives 4.7 lights read a pixel in place of 7.1.
- A flashlight alone still costs a porch 0.20 to 0.27 ms over the parent, with the parent's own stage. Nobody has shown why. Time the same shader on the parent's mesh, without the strips along walls.
- What does not help: the registers are at the parent's groups already (L-2FLNQGNOOXHDRXEO).
- The strips along walls stay (the coordinator): cheaper is welcome, off is not.
