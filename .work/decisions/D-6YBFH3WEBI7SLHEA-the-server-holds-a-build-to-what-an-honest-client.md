---
status: accepted
importance: structural
date: 2026-12-07
read_if:
  - you change what the server checks before a block is broken or placed
  - you add an action a client aims at the world
refs:
  - core/src/build.rs#judge
  - core/src/build.rs#aim
---

# D-6YBFH3WEBI7SLHEA The server holds a build to what an honest client can aim: a clear ray for a break, a solid face in sight for a placing

## Context
Slice 6c's server applied a break or a placing on reach, a held chunk and occupancy alone. An honest client aims along a ray from the eye, so it only breaks what it sees and places against a face; a modified client was not held to that. The Opus review of the slice raised it and the owner chose on the 2026-12-07 dig-rules sheet.

## Decision
The server denies a break it cannot trace from the player's eye and a placing that does not rest on a neighbouring solid face in sight. It judges with the same aim the client uses.

## Why
Everything is breakable and sieges emerge from bash costs (D-T5XZ24HUDQ6WR2KP); breaking through a wall without touching it goes around them. One aim in the core, used by both ends, keeps client and server from disagreeing about what can be reached. A placing that may float was offered as a building freedom and declined.

## Consequences
Walls mean something from the first playable on. Slice 9's denials gain this reason, with its rollback. The check costs one bounded ray walk a build on the tick.
