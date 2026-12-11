---
date: 2026-12-10
read_if:
  - optimising the terrain shader's carried-light loop
refs:
  - client/src/terrain_cull.c#terrain_cull_list
---

# L-ABW7MWOMT4JOWVFK Overdraw dominated terrain's cost under carried lights; a per-light box test did not pay

## Observation
On the reference machine, in walkers' close views under two view-covering carried grids, overdraw cost about 1.9 ms of terrain's p99. Testing each light against its lit box as well cost about 0.35 ms more than it saved.

## Why it matters
Merged grids' boxes cover the view, so nearly every fragment passes a box test and pays for it; cut hidden fragments first. It stops being true if lights stay small against the view (unmerged, short reach), where a box test would reject most fragments.
