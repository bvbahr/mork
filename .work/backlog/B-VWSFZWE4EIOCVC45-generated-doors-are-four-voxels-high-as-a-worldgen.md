---
created: 2026-12-08
priority: '2'
---

# B-VWSFZWE4EIOCVC45 Generated doors are four voxels high, as a worldgen shape number in content

## Why
Generated doors are three voxels (1.5 m), under the 1.8 m player box, so no player can walk through a door the world generates; the owner chose to raise them (drive-calls/2026-12-09-doll-scale, door-height = raise-doors).

## Notes
- Owner, drive-calls/2026-12-09-doll-scale (door-height = raise-doors): generated doors are 3 voxels (1.5 m; core/src/world/worldgen.rs, the storey's door carve and its comment), under the 1.8 m player box, so no player can pass one. Raise to 4 voxels (2 m) and make the height a shape number in content (MorkShape), as D-QM2KRIGLVLWDQP7E keeps worldgen's shape numbers; storeys are 8 voxels (minimum 7), so it fits. Saves are refused, as any worldgen change before 1.0 (D-D6P6OYIFXHKOTV7Z).
