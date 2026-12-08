---
created: 2026-12-08
---

# B-XRNK5LCMMLDOPWP2 Perf: index the characters by player instead of scanning the table each tick a takeover waits

## Why
While a takeover waits for the earlier session to end, the sim looks the player's character up again every tick with a scan of the whole table (server/src/sim.rs#admit, server/src/characters.rs#find). At 256 characters it costs nothing worth measuring; at MAX_CHARACTERS it would.

## Notes
perf. The owner kept capacity at 256 for LAN play and set the character lookup index to wait for slice 11b (owner, 2026-12-07); build it with 11b's character work, or when capacity grows.
