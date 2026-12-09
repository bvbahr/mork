---
phase: execute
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

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
