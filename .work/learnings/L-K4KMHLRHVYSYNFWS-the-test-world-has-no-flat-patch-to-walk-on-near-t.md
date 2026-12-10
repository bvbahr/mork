---
date: 2026-12-10
read_if:
  - a scenario walks a player over a shape of ground
refs:
  - server/tests/support/mod.rs
---

# L-K4KMHLRHVYSYNFWS The test world has no flat patch to walk on near the origin

## Observation
No 7 by 16 voxel patch within 64 m of the origin is flat in the test world, and small rocks float in it, one over the origin; spawns that now stand on the highest ground made walks that relied on where a player landed start on a rock.

## Why it matters
A scenario whose walk means a shape of ground makes that ground itself (support::level) rather than relying on where its player spawns.
