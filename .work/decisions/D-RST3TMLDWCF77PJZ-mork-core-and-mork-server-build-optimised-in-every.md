---
status: accepted
date: 2026-12-08
read_if:
  - you change Cargo profiles
  - a test bounds a time that the core's or the server's speed decides
refs:
  - Cargo.toml
  - server/tests/world.rs
supersedes:
  - D-UMDLUXUBCEDIXSMV
---

# D-RST3TMLDWCF77PJZ mork-core and mork-server build optimised in every profile

## Context
Unoptimised meshing in a dev build starved the server's tick thread in the world tests, which run several clients with meshing workers beside a server whose tick budget they assert. Later the server's own tick work showed the same: an edit built unoptimised cost more than its share of the tick (2.2 ms against 1.39 locally, 0.52 optimised), so a full desk overran the tick the tests hold it to, and main's CI went red.

## Decision
mork-core and mork-server are built at opt-level 2 in dev builds as in release; debug assertions and overflow checks stay on.

## Why
The tests no longer measure the game's timing (D-XZPKTZAKR3B25SHE), past the windows `.config/wall-windows.txt` lists: most until slice/test-shape's steps 4 and 5 remove them, its "4a, then 6" entries in release runs until its step 6. Optimising the packages under test keeps the suite fast with their checks on, and the suite's coarse CPU limits lean on it; the test code and the rest of the workspace keep a plain debug build.

## Consequences
A bound that holds only because of this is coupled to the profile (B-LCRKFUSRH743OFQ5). Bounds the release build can keep and a debug build cannot, as an edit drawn within 4 frames, are held in the measured `world` scenario on the reference machine, and a debug run only checks the outcome.
