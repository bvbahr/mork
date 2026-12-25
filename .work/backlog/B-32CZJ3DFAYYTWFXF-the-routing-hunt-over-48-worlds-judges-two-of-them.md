---
created: 2026-12-24
---

# B-32CZJ3DFAYYTWFXF The routing hunt over 48 worlds judges two of them

## Why
`server/src/sim/hunt_floor.rs`, run by hand, is what says whether a change to route finding serves a horde worse. On task/straight-walk it takes 2 of its 48 worlds (seeds 8 and 33): in the others some hunter on cold ground has not seen a player and asked for a heading by its 150th tick, as a new mob waits for its turn in the reduced tier's round. One that first sees at tick 150 has no tick left either, since that is also the tick by which it must have been served. So a routing change could make a horde worse and nobody would see it.

It costs nothing while no enemy finds routes (D-4CAVBY52XNUR55NB), and it is needed before one does.

## Done-when
- The hunt judges at least 40 of its 48 worlds, and a hunter's time to be served counts from its first look.
- It fails on a build whose hunters are served worse.
