---
created: 2026-12-28
---

# B-ICXWFGD3AWBXNLRP A lit hollow shut in the ground shines through beside a crease

## Why
A carried light in a voxel that is shut in natural ground on all sides can light the ground outside, beside a crease. The client
knows a facet's plane and not where the facet ends: a hollow may lie before the endless plane and still be behind the ground.
The players have had this since the ground was faceted; `task/never-darker` made it rarer and did not end it.

Measured on 12 scenes of tunnels, rough caves and brows, a lamp of level 13 in every shut hollow of one voxel, points within 2.6
voxels of it, without those in the hollow and in the voxel under it. Largest level drawn, and the share of points at a level or more:

| ground | before the branch | after |
|---|---|---|
| flat | 5.13, 0.248% | 4.20, 0.301% |
| slope | 12.07, 1.149% | 12.73, 0.212% |
| wall | 11.89, 0.350% | 12.80, 0.355% |
| leans out | 11.74, 0.691% | 12.63, 0.102% |

An open tunnel under a crust of one voxel lights nothing outside, whichever way the ground leans
(`a_lamp_in_a_tunnel_under_a_thin_crust_does_not_light_the_hill`): what is left takes a lamp in a hollow of one voxel, beside a crease.

## Done-when
- A lit hollow shut in the ground draws 0 on ground outside, upright and leaning out, and the test
  `a_hollow_shines_through_ground_that_leans_out_only_beside_a_crease` says 0 where it now has a cap of 7.

## Notes
- Scenes: `round` and `rough` in that test. The worst of rough ground: a hollow at 14:11:5 seen at 14.53, 10.08, 4.98.
- The shader would have to know more of the ground than one facet's plane, as a bit a voxel for what the ground fills.
