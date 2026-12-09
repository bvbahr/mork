---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you change how chunks are meshed, lit or uploaded
  - you size the client's session block
refs:
  - core/src/pages.rs
  - core/src/replica.rs
  - client/src/terrain.c#terrain_upload
---

# D-F63WDL4UOI764WSK A chunk is lit and meshed by one worker job into fixed pages that the GPU mirrors one to one

## Context
D-ZS43UVPNS5JBWJAV draws terrain from paged shared storage; the client's session block is sized once and frozen (D-VJ4AJBXXRDPTBKNA), and a mesh's size is not known before it is built.

## Decision
One worker job lights a chunk from its resident neighbours and meshes it, writing quads into fixed-size pages taken from a pool in the session block. The GPU holds a page store of the same count, and each frame copies only the pages that changed, then draws the pages that survive culling.

## Why
Fixed pages give a mesh of any size a place without allocating, and a one-to-one mirror makes an upload a copy of ranges, never a repack. Lighting and meshing in one job keeps the light a mesh reads from ever being out of step with the blocks it meshes.

## Consequences
Pages are about 90% full, so slots not drawn are a small cost. A mesh that finds no free page is counted, and made again once pages are given back (`wake_out_of_pages`); the page count is derived from the view distance (D-ZNEPML7YU2PGJMU4).
