---
created: 2026-12-10
---

# B-CK3AN6JPOO6BD5VQ Take the spawn from the terrain, and tie the server's spawn to the client's visit

## Why
Where a player first stands is the world's to say: the spawn (players.spawn_x and spawn_z, core/src/content/server.rs) assumes the world near the origin, and nothing ties the server content's spawn (content/local/server.libsonnet) to the visit cube in the client's (content/local/client.libsonnet). A world generated differently, or a content change to one side alone, puts the player where the world or the client does not expect.

## Notes
A player now stands on its column's highest ground (task/spawn-standing), so this is about which column, not about landing in solid ground. Split from B-VXMLRC5DXCKQLQL7 (overarching review 33), which keeps the keys.
