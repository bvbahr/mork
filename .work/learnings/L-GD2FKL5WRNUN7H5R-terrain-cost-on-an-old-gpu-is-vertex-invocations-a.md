---
date: 2026-12-04
read_if:
  - you budget or optimise terrain drawing
refs:
  - client/src/terrain.c#terrain_cull
  - client/src/terrain_cull.c#terrain_cull_list
---

# L-GD2FKL5WRNUN7H5R Terrain GPU cost follows drawn runs within a viewpoint, not live pages

## Observation
On the reference Radeon VERDE the 9-chunk view drew 1.2M quad slots at 28.9 ms. Cutting resolution to 320×180 barely moved it (27.4 ms); even a vertex shader returning at once took 23.9 ms. Frustum and fog culling cut it to 9.5 ms. When whole pages were drawn, the 128 m viewpoints fit about 1 ms plus 1.17 µs per drawn page.

With runs drawn (D-ZNEPML7YU2PGJMU4), nine stationary horizon windows at 32–192 m on 7594480851 gave terrain GPU p99 upper bounds of 530.51 µs + 0.272668 µs per drawn run by least squares (R² 0.9967; largest absolute residual 0.241 ms). The framed crowd’s 6,136 runs predicted 2.204 ms but measured 2.933 ms (U-25AUAKLX5ZM3LGZ3).

## Why it matters
Avoiding vertex work through culling and coarser distant meshes matters more here than saving fragments. Four 16-slot runs normalize to 1.091 µs of slope per old 64-slot page, not evidence of a speedup across different scenes and shaders. Live pages include work never drawn, and even drawn runs cannot set a universal cap for the 7 ms share across viewpoints.
