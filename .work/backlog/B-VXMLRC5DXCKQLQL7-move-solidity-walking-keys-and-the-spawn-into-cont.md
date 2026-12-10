---

---

# B-VXMLRC5DXCKQLQL7 Move the walking keys and the spawn into content and terrain

## Why
Code is logic and content is moddable: which keys move the player and where a player first stands are a modder's to change.

## Notes
- The walking keys are a table in client/src/window_main.c.
- The spawn (players.spawn_x and spawn_z, core/src/content/server.rs) assumes the world near the origin (a player now stands on its column's highest ground, task/spawn-standing); it should come from the terrain, and nothing ties the server content's spawn (content/local/server.libsonnet) to the visit cube in the client's (content/local/client.libsonnet).
- Solidity is done: the sim reads it from the block table (server/src/residency.rs, solid).
