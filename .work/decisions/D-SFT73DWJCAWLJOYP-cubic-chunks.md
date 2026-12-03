---
status: accepted
date: 2026-12-04
read_if:
  - you touch chunk layout, streaming, interest areas, meshing or lighting
refs:
---

# D-SFT73DWJCAWLJOYP Cubic chunks

## Context
Verticality matters: basements, tall buildings, mountains. Column chunks (skelly stores whole columns) make interest and streaming two-dimensional, loading whole columns of air and rock.

## Decision
The world is divided into cubic chunks, and interest is a 3D volume. The chunk size (16³ or 32³ at half-metre blocks) is chosen by measurement on turd1; the owner leans 16³.

## Why
Cubic chunks stream and subscribe only what is near in all three axes, which deep basements and tall buildings need.

## Consequences
- Skylight depends on unloaded chunks above. A per-column height map of the topmost opaque voxel solves this: the generated part comes from the seed, and edits update it. Sky visibility then floods sideways with a capped range, so relighting stays bounded.
- The lighting model is decided together with the chunk model, early, through a spike.
