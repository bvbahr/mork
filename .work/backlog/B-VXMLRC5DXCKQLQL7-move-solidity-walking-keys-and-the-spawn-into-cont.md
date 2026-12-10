---

---

# B-VXMLRC5DXCKQLQL7 Move the walking keys and the spawn into content and terrain

## Why
Code is logic and content is moddable: which keys move the player and where a player first stands are a modder's to change.

## Notes
- The walking keys are a table in client/src/window_main.c.
- The spawn (players.spawn_x and spawn_z, core/src/content/server.rs) assumes the world near the origin (a player now stands on its column's highest ground, task/spawn-standing); it should come from the terrain, and nothing ties the server content's spawn (content/local/server.libsonnet) to the visit cube in the client's (content/local/client.libsonnet).
- Solidity is done: the sim reads it from the block table (server/src/residency.rs, solid).
- The kit slots' keys are content already (controls.kit_slot_keys, core/src/content/client.rs), named through core/src/content/keys.rs#key_code: the walking keys can follow that mechanism. It names only digits and capital letters, so a function key, the usual home of a debug toggle, cannot be bound until it learns more names. Nothing checks a content key against the fixed walking keys (window_main.c's KEYS): kit_slot_keys ["W"] loads, and W then both walks and wields; moving the walking keys into content lets the load refuse a key bound twice (overarching review 32, finding 4).
- Also the free-pointer key (FREE_POINTER_KEY, Escape, client/src/window_main.c), which key_code names no Escape for yet; Escape is taken even while the pointer is free, so a second meaning for it moves the pointer's use with it (task/mouse-look)
