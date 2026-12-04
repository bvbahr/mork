---
created: 2026-12-05
---

# B-VXMLRC5DXCKQLQL7 Move solidity, walking keys and the spawn into content and terrain

## Why
Code is logic and content is moddable: what is solid and which keys move the player are a modder's to change.

## Notes
- Collision decides what is solid in code, not from the block table (5b's content pipeline is the natural place).
- The walking keys are a table in client/src/window_main.c.
- The spawn assumes the world near the origin and can land in solid ground; it should come from the terrain, and nothing ties server.json's spawn to the visit cube in client.json.
