# Plan: from the first playable version to main (`task/playable-ground`)

The build of the first version is done and stands in the branch's history. This is what is left.

## Decisions that still hold
1. **New ground beside old.** `worldgen.faceted` is a switch, so that main's worlds and tests stay as they are, to the bit. The switch, the old generator and `core/src/world/slope/` go when the new ground becomes the only one.
2. **Squares behind `MapSquares`.** Callers ask it and never build on their own thread. What stands behind it now is a table that fills on demand; `task/square-table` puts the final one there. On main no square may come late, however seldom (the owner, 2026-12-24).
3. **The voxel's word is unchanged** (D-WAOXUGTAMGD2HA2M): a mark is whole or nothing, read from the ramp's mode. So neither the wire nor the save knows of facets.
4. **An edit is one voxel on the wire.** Both sides work out its slivers alike, at most 7 voxels in 4 chunks. The answer names the version of the first chunk only, which can leave a sliver standing for a second or two when a message is lost.
5. **Sight, sound, sky and light read whole voxels.** Right enough for the first version; how far that may stay is a question for main.
6. **A block is drawn as what it is, and steepness never decides what it is** (D-A5UPBR5U7245ETQY). Its layer does, and the country says what the layers are made of. This replaces rock by the steepness of the 2 m cell (987c72732).

## Rock as a country's own ground
The owner's yes of 2026-12-26. The round of fixes it waited for is in task/new-ground since 7aae58cb2.
- **Content:** a country may name its own `surface` and `subsoil`; without them it has those of `worldgen.roles`. Crags and mountains name rock for both. No code names a country or a material.
- **Which country:** the nearest one, judged for the column of half a metre and not for the 2 m cell, or the border would run in the steps of 2 m that rock by steepness had. One function answers for near and coarse chunks and for a sliver whose owner isn't loaded (`Map::layers`, on task/rock-ground).
- **Cost:** a chunk that surely lies in one kind of ground has one answer, and only the others ask by the cell and then by the column. What is sure is proven from how fast the slow fields can change (`Map::layers_about`). The generator's bench says before and after (`map_chunk::bench`).
- **What comes with it, to be looked at and not guessed:** digging there is digging rock, with rock's toughness and yield; pines root in bare rock; farms and villages in crags and mountains stand on it; the start is farmland, so a new player meets none of it at once.
- **Pictures first,** for the owner, on task/woods-and-rocks so that the trees are in them: crags and mountains from near and afar, a border with grass, a wood and a farm on rock. It goes in when they have seen them.
- It changes the world, so `WORLDGEN_VERSION` goes up with it.

## Steps
1. The owner plays it. What they say comes first in the next step.
2. One round of fixes, from their word and from the list "Before main". Rock as a country's own ground comes right after it.
3. Trees and rocks (`task/woods-and-rocks`) go on top, on a branch of their own.
4. The horde's lead lets hordes come out on facets: `PointReader::ground_height`, and `open_land_solid` with it.
5. The reference machine measures a tick with 256 hunters on facets (8 ms) and the frame (terrain 7 ms, all 14 ms; D-CBCY4M2MH23FPM7A).
6. The list "Before main" is worked off, or each point left on it has the word of who owns it.
7. Main, when the horde's lead agrees.

The list is `gpc21:/opt/coding/share/mork/new-ground/before-main.md`. It stays there as long as several branches and two sessions add to it, and moves here when step 6 starts.
