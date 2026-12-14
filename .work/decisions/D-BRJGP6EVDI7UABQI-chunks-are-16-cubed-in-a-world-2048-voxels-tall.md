---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you touch chunk layout, meshing, streaming, the view distance or the sim's reach
  - you size anything per chunk or per column
  - you change how deep or high the world goes
refs:
  - core/src/world/coords.rs
---

# D-BRJGP6EVDI7UABQI Chunks are 16 cubed, in a world 2048 voxels tall

## Context
Cubic chunks (D-SFT73DWJCAWLJOYP) left the edge open between 16 and 32, to be chosen by measurement together with lighting. The chunk-light spike benched both on the build machine and on turd1, and positions are bounded vertically (D-NSOU4ADVCOQXUYOB).

## Decision
- The chunk edge is 16 voxels.
- The world spans 1024 voxels below and above zero.

## Why
- The remesh after one edit lands in a frame. At 16 it stays under 1.5 ms at p99 on turd1, even for a glowstick or a far roof; at 32 a glowstick reaches about 8 ms, which would hitch a 60 fps frame.
- Streaming is finer at 16: each arriving chunk is lit in tens of microseconds rather than hundreds, and a client's held volume takes less memory.
- 32 wins only on lighting a whole region at once and on chunk and draw counts. Draw counts are the client's problem to batch, while edit cost is not avoidable.
- The vertical range is a design choice, not a cost: per-column data, held volumes, the sim's reach and edit costs do not grow with it, and only rare whole-column work would halve at a smaller range. It leaves room for deep mines and tall builds without a later format change.

## Consequences
- The client batches chunk meshes into shared buffers, so the higher chunk count does not become a draw-call count.
- A chunk's vertical coordinate fits in a byte.
