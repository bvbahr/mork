---
date: 2026-12-11
read_if:
  - you add a client file to unit-test, or a unit-test test of client code
  - a client file needs both the core's arithmetic and a unit test
refs:
  - client/src/camera_view.c
  - client/src/terrain_cull.c
---

# L-L442GBFULEZ7UFD4 unit-test links no core library, so a client file it tests calls nothing of the core

## Observation
To test the sector cull in unit-test, the camera's pure view functions had to move out of camera.c into camera_view.c: camera.c places the camera with the core's position arithmetic, and unit-test links no core library, so any file it links must call nothing of the core (task/sector-cull).

## Why it matters
Splitting a client file by what it links keeps unit-test core-free, which is cheaper than linking the core into it; a client file that mixes pure geometry with core calls cannot be unit-tested until it is split that way.
