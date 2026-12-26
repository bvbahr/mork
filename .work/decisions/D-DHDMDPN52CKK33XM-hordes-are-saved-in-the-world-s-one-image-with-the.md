---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you change what is saved of hordes or mobs
  - you change where content's hordes are placed
refs:
  - server/src/sim/herds.rs#seed_new_world
  - server/src/sim/herds.rs#capture
---

# D-DHDMDPN52CKK33XM Hordes are saved in the world's one image with the bodies, and content seeds them only in a new world

## Context
Zombies come out and fold at any moment, so bodies and counts are only right together. Live mobs persist and content places mobs in a new world only (D-REPCQO4RHZF3I3F3); the world is one image, replaced whole (D-AFK5LZ6EBNA5JZ4Z).

## Decision
The table of hordes goes into that image with the bodies, taken on the same tick: how far each horde has come with coming out, which horde each live zombie belongs to, and the next horde's number. Content's hordes are drawn when a world is made, and never again.

## Why
- Saved apart, a stop between the two would double a zombie or lose it.
- A horde's number is never used again, because everything drawn for it follows from the server's secret seed and that number: a number used twice would repeat its way.
- A search that began anew at each start would try the refused spots again first.

## Consequences
- After a kill the world is as its last finished save has it, bodies and hordes alike.
- A change to content's hordes shows in new worlds only, and a save with more of them than content has room for is refused by name.
