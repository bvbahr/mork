---
date: 2026-12-24
read_if:
  - you write noise in whole numbers, or change its scale or its bits
  - you judge generated ground by figures alone
refs:
  - core/src/world/worldgen.rs#surface_height
---

# L-XSENTFMFV4RB3ZS6 Slow noise with too few bits of fraction leaves terraces that slope checks do not see

## Observation
In the map layout's sketch, slow noise worked out with too few bits of fraction left fine terraces in gentle ground. The checks on slope, and on whether chunks agree, said nothing of it. A map drawn from above showed it. The fields have 16 bits since, but the figures from before were not kept, so the cure is not proven.

## Why it matters
Noise in whole numbers invites few bits, and gentle country is where that shows. No check on steepness finds it: hold a node against the line between its neighbours, and look at a map from above.
