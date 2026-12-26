# Plan: from the first playable version to main (`task/playable-ground`)

The build of the first version is done and stands in the branch's history. This is what is left.

## Decisions that still hold
1. **New ground beside old.** `worldgen.faceted` is a switch, so that main's worlds and tests stay as they are, to the bit. The switch, the old generator and `core/src/world/slope/` go when the new ground becomes the only one.
2. **Squares behind `MapSquares`.** Callers ask it and never build on their own thread. What stands behind it now is a table that fills on demand; `task/square-table` puts the final one there. On main no square may come late, however seldom (the owner, 2026-12-24).
3. **The voxel's word is unchanged** (D-WAOXUGTAMGD2HA2M): a mark is whole or nothing, read from the ramp's mode. So neither the wire nor the save knows of facets.
4. **An edit is one voxel on the wire.** Both sides work out its slivers alike, at most 7 voxels in 4 chunks. The answer names the version of the first chunk only, which can leave a sliver standing for a second or two when a message is lost.
5. **Sight, sound, sky and light read whole voxels.** Right enough for the first version; how far that may stay is a question for main.
6. **Material follows steepness**, by the 2 m cell, with the walking limit as the border, so that one sees where one can walk. Waits for the owner's word.

## Steps
1. The owner plays it. What they say comes first in the next step.
2. One round of fixes, from their word and from the list "Before main".
3. Trees and rocks (`task/woods-and-rocks`) go on top, on a branch of their own.
4. The horde's lead lets hordes come out on facets: `PointReader::ground_height`, and `open_land_solid` with it.
5. The reference machine measures a tick with 256 hunters on facets (8 ms) and the frame (terrain 7 ms, all 14 ms; D-CBCY4M2MH23FPM7A).
6. The list "Before main" is worked off, or each point left on it has the word of who owns it.
7. Main, when the horde's lead agrees.

The list is `gpc21:/opt/coding/share/mork/new-ground/before-main.md`. It stays there as long as several branches and two sessions add to it, and moves here when step 6 starts.
