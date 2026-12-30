---
status: accepted
date: 2026-12-28
read_if:
  - you change the colour of a natural block, a tree or a road
  - you prepare the new light's pictures
refs:
---

# D-VXNGHFJ6V2PGBVJN Rock is sandy with grey gravel roads, and the other colours are set once, dry, with the new light

## Context
The sheet landscape-colours (`gpc21:/opt/coding/share/mork/landscape-colours/`) asked for the colours of grass, dirt and trees, with three new palettes beside today's, and for the rock's, with sandy and grey rock. Gravel roads are the same block as the rock and can't be seen on it.

## Decision
The owner, 2026-12-28:
- Rock is sandy, and gravel roads are a grey block of their own. "we want the desert/dry dirt look and feel".
- Grass, dirt and trees keep today's colours until the new light comes, and are then set once.

The lead's reading, told to the owner: the dry look is where the grass, dirt and trees go too when they are set, so what is shown with the light starts from the dry palette (`tuned` of trial/landscape-colours), not the greener one.

## Why
Colours look different in the new light, so setting them before it would mean setting them twice. The rock doesn't wait: it is a flat grey over a third of the land around the start.

## Consequences
- The rock starts at 165 153 132, as in the pictures (trial/rock-mood); gravel takes the stone's grey of today. Rock may need less warmth in the new light.
- A block for gravel changes what a country is made of, so WORLDGEN_VERSION goes up, and the block is as tough as stone (D-SZX7757CNX3HFAQY).
- Until the light is in, sandy rock lies beside bright green grass.
- The light's trial no longer waits for colours: its views take today's palette and the dry one.
