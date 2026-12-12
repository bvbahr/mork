---
date: 2026-12-12
read_if:
  - culling beam walks in the fragment shader
refs:
  - client/src/beams.h#beam_light
---

# L-VCKWO74LT757ZCNY Ranking beams to skip walks cost time even with one beam

## Observation
On radeonsi the per-fragment selector increased mean terrain time by 1.797 ms even for one beam, where ranking could save nothing. The many-beam case still missed both ordinary GPU limits.

## Why it matters
Counting walks that a shader could skip ignores what every fragment pays to select them. Dynamic indexing of 31 strength pairs could increase register pressure or spill, but instructions and control flow changed too. Neither registers nor scratch were measured, so this comparison cannot identify the cause or price a different cull.
