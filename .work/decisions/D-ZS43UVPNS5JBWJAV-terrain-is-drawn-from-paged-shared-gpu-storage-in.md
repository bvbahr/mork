---
status: accepted
date: 2026-12-04
read_if:
  - you change how chunks are meshed, uploaded or drawn
  - you add a shadow-casting light or a render pass
refs:
  - spike/chunk-light/client/gpu.c#gpu_init
  - spike/chunk-light/client/stream.c
---

# D-ZS43UVPNS5JBWJAV Terrain is drawn from paged shared GPU storage in one draw, camera-relative, with one shadow-casting flashlight

## Context
The chunk-light spike drew a streamed 16³ world with sky and block light on an RTX 3080 Ti, turd1's Iris Xe and rob1's Radeon HD 8890M, all headless.

## Decision
- Chunk meshes live in fixed-size pages of one shared GPU buffer; the visible pages are drawn in one draw call, two with the flashlight's shadow pass.
- Vertices are relative to the camera's chunk, so precision holds far from the origin (D-NSOU4ADVCOQXUYOB).
- One flashlight casts shadows; other lights do not, until a measured need.

## Why
- Draw calls and buffer binds cost CPU on every driver, and the old GPUs we must run on are the ones that pay most; paging keeps uploads small and the draw count flat however many chunks load.
- Camera-relative positions keep f32 exact in a horizontally unbounded world.
- A shadow pass costs a second draw of the visible world (1.1 ms on rob1); one is affordable, several are not yet.

## Consequences
- The page pool needs unloading and a high-water budget (backlog).
- On rob1 the camera pass is 6.4 ms p50 for about 1.2M quads, so distant terrain needs reducing (occlusion culling, coarser far meshes) before a 60 Hz budget holds there.
