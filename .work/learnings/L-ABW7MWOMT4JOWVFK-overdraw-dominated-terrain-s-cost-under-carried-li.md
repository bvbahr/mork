---
date: 2026-12-10
read_if:
  - optimising the terrain shader's carried-light loop
refs:
  - client/src/terrain.c#list_seen
---

# L-ABW7MWOMT4JOWVFK Overdraw dominated terrain's cost under carried lights; a per-light box test did not pay On the reference machine, walkers' close views with two view-covering carried grids: overdraw cost about 1.9 ms of terrain's p99. Adding a test of each light against its lit box cost about 0.35 ms more than it saved, because merged grids' boxes cover the view, so every fragment passes it.

## Observation
TODO: what was discovered, as a cue (where to look via `refs`), not a description of the code.

## Why it matters
TODO: what it changes for future work, and when it would stop being true.
