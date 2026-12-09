---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - generated doors are 4 voxels (2 m) high, read from a worldgen shape number in content, not a literal in worldgen
  - a test shows a generated door passes the 1.8 m player box
  - WORLDGEN_VERSION and the pinned worldgen fixtures move as the worldgen rules require, and saves are refused as D-D6P6OYIFXHKOTV7Z says
  - CI green
---

# task/door-height

## Purpose
Generated doors are 1.5 m high, under the 1.8 m player box; raise them to 2 m, with the height a worldgen shape number in content, so that a player can walk into a generated building.

## Scope
In: the door's height as a `MorkShape` number (validation, structural identity, both content packs that carry a shape), the door carve in worldgen, WORLDGEN_VERSION and the worldgen pin, a test that the player box passes a generated door, and every comment that states the door's height.
Out: the door's width and place, the window band, and any other building shape.

## Context & constraints
Worldgen is bit-exact across platforms (D-276Z5EFVMZJ73CIW); its shape numbers are content, in the structural identity (D-QM2KRIGLVLWDQP7E, D-4E4CXEBLW34HYYGO); a worldgen change refuses saves before 1.0 (D-D6P6OYIFXHKOTV7Z). Storeys are 8 voxels, validated to at least 7.

### Origin
Promoted from backlog: B-VWSFZWE4EIOCVC45 Generated doors are four voxels high, as a worldgen shape number in content

### Why
Generated doors are three voxels (1.5 m), under the 1.8 m player box, so no player can walk through a door the world generates; the owner chose to raise them (drive-calls/2026-12-09-doll-scale, door-height = raise-doors).

### Notes
- Owner, drive-calls/2026-12-09-doll-scale (door-height = raise-doors): generated doors are 3 voxels (1.5 m; core/src/world/worldgen.rs, the storey's door carve and its comment), under the 1.8 m player box, so no player can pass one. Raise to 4 voxels (2 m) and make the height a shape number in content (MorkShape), as D-QM2KRIGLVLWDQP7E keeps worldgen's shape numbers; storeys are 8 voxels (minimum 7), so it fits. Saves are refused, as any worldgen change before 1.0 (D-D6P6OYIFXHKOTV7Z).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on task/door-height; then the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Doors 4 voxels, from content: `MorkShape::door_height` (core/src/world/worldgen.rs), 4 in both content packs that carry a shape (mork.deadvox.site-generation, mork.test); the carve reads `1..=door_height`, no literal. Validated to `1..=storey - 1` (under the ground floor's ceiling; the 7-voxel least storey holds a 4-voxel door), tested in `every_role_names_a_block_and_every_shape_is_bounded`; fed to the structural identity.
- Player box: `the_player_walks_through_a_generated_door` (core/src/movement.rs, outside the float-free world module) walks the base player (1.8 m, radius 0.3) a second at the base set's generated door: wholly past the wall at 4 voxels, stopped at the wall at 3. Local targeted run: 5 worldgen tests ok, mork-core lib 222 ok.
- Version and pin: WORLDGEN_VERSION 1 → 2. The old pin's box held no building (plot 0 0 has none with seed 0x5eed), so the door change left its hash unmoved; the box is now around the first plot's building's door at seed 5, pinned (2, 12_492_253_861_653_831_957), and a door of 3 moves it (checked locally). Saves: none is written yet; the handshake declines a peer of another worldgen version, and the structural identity, which a save is to record (D-D6P6OYIFXHKOTV7Z), moves with the shape.
- CI green: run 48226684410 on task/door-height (linux check, test, scenarios; windows)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: the worldgen pin claimed to span the first plot's building, but with its seed that plot had none, so no building rule was pinned; a pin's coverage holds only once a change it should catch is seen to move it.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 door height a shape number, 4 voxels; WORLDGEN_VERSION 2; the pin's box moved onto a building's door
- 2026-12-09 CI 48225134523 failed check: the walk test used floats in the world module; moved to movement's tests
- 2026-12-09 CI 48226098994 failed clippy manual_midpoint in the walk test; i32::midpoint
- 2026-12-09 phase execute → finalize
