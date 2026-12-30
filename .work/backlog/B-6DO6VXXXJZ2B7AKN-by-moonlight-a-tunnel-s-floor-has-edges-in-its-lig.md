---
created: 2026-12-28
---

# B-6DO6VXXXJZ2B7AKN By moonlight a tunnel's floor has edges in its light on thin triangles

## Why
By moonlight the floor of the road tunnel by voxel (-424, 56, 4309) has edges in its light: 450 pairs of neighbouring pixels a step of three quarters of a level or more apart, up to 1.8 levels, in one view from the tunnel's mouth. The light check fails on one such pair on open ground.

The corners that meet there have one light, so it is not two rules side by side. In the one place looked into, light falls from 3 levels to 0 within a voxel, a cell cut by voxel meets a whole one, and thin triangles (a quarter of a voxel wide) carry the whole fall across. It is dark there and hard to see in the picture.

The old baked light had 114 such pairs, up to 1.6 levels, in the same view, but 22,929 pixels darker than the sim. Now none is.

## Done-when
- The light check finds no edge in that view, and still no pixel darker than the sim
- Triangles and mesh time of a changed chunk stay as they are, or the coordinator has agreed to what it costs

## Notes
- Found by U-7V2OKNSWCIXDXU2T (0ccab535f). The set and the picture are on the shelf: `never-darker/tunnel-moonlight.content.ts` in place of `content/sets/tunnel-lamp.content.ts`, then `harness run tunnel-lamp`, viewpoint `mouth`; and `never-darker/tunnel-floor-moonlight.png`.
- `split_cell_poly_on_faces` and the ear clipping in `emit_natural_poly` (core/src/world/mesh/facets.rs) choose the triangles. They go by area, not by light.
- By daylight too (task/air-and-sun, 3c4b145d2): `still-light still-mouth-noon` has 306 such pairs on a road tunnel's floor at the foot of its wall, `still-mouth-lit` 111, and a second tunnel near (1353, 4896) m 57. In that view 27 % of the samples are left unjudged, over the 10 % allowed, likely walls that lean out with no open voxel over them (inferred).
