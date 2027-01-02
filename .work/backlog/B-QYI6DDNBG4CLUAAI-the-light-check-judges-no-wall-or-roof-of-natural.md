---
created: 2027-01-02
---

# B-QYI6DDNBG4CLUAAI The light check judges no wall or roof of natural ground, so the cave pictures look at the floor

## Why
The light check holds no wall and no roof of natural ground to the sim: the rock shuts their voxel and the one over it, and it takes its light from the voxel over the point alone. In the road tunnel it leaves out 16 to 36 % of the pixels of a view that shows them, and a view may leave out 10 %. So the pictures of a dark cave (`glow-cave`, `sky-day-enclosed`, `sky-night-enclosed`) look at the floor on the new ground, and a wall or a roof drawn too dark there would be seen by nobody but core's tests of the mesh.

## Done-when
- A wall's or a roof's pixel is held to the open voxel before it, and one drawn darker than that fails the check
- The cave views show walls again and pass

## Notes
- Found by merge 3 of task/base-on-facets (2027-01-02); its trial runs left out 259,239 of 902,135 pixels in `glow-cave`'s `behind`.
- `judge` and `Sim::over_ground` in `core/src/replica/check.rs`. Main gets only repairs once the new ground is in, so this is for the check in Blood, when it is ported.
