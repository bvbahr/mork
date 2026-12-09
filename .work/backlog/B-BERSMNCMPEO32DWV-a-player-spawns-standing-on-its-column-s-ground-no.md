---
created: 2026-12-09
priority: '3'
---

# B-BERSMNCMPEO32DWV A player spawns standing on its column's ground, not dropped from above it

## Why
The owner (2026-12-09, judging play-in-eyes): a player spawns a few metres up and drops to the ground. spawn_state places it spawn_height_m (6 m in content) above the terrain seed's surface on purpose, since that surface knows neither buildings nor edits; but a player who drops on every join reads as a fault.

## Notes
- Stand the player on the column's highest solid voxel once its chunks are resident (buildings and edits included), and spawn_height_m goes.
