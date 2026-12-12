---
created: 2026-12-12
---

# B-DICIGF57OE64DZ7X Check the beam bounds and pose on a LitActor

## Why
The box size and the walk staying in it depend on bounds that the replica checks for other LitActor fields but not the optional beam.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
From U-5DSCAMANDQYKV3QI. Cover level, range against MAX_CONE_RANGE_VOXELS, finite eye and look, and agreement between the beam's eye voxel and the actor's eye. Exercise invalid inputs at the replica boundary.
