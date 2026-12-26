---
date: 2026-12-26
read_if:
  - you set up a demo or a scenario in which players or mobs cross open ground
refs:
  - core/src/world/worldgen.rs#MorkSteppedGround
---

# L-CWE57WA43TW3LTLT Nobody can walk far on the base land, so what crowds do in the open is judged on stepped ground

## Observation
Measured on 2026-12-26 over 1.6 million columns of the base set's land: a quarter of the neighbouring ones differ by two blocks or more, which neither a player nor a zombie steps up. The longest straight way three metres wide without such a step was 33.5 m. A demo of hordes there had passed a check of its coordinates and a visit without a window; a client that simply held one key stood still after a few metres. Generated houses are no better: no seed of some two billion gave level ground before a building's door, and the first demo of a pack at a door had a pit in front of it, where the zombies stuck.

## Why it matters
What a horde or a chase does over open ground cannot be judged on that land. Until the new ground is on main it is judged on laid, stepped ground, and a demo is walked by a client that holds a key before anybody is asked to look.
