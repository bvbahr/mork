---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you touch chunk layout, streaming, the view distance, meshing or lighting
refs:
  - core/src/world/coords.rs
---

# D-SFT73DWJCAWLJOYP Cubic chunks

## Context
Verticality matters: basements, tall buildings, mountains. Column chunks (skelly stores whole columns) make interest and streaming two-dimensional, loading whole columns of air and rock.

## Decision
The world is divided into cubic chunks, and interest is a 3D volume. Chunks are 16³ at half-metre voxels (D-BRJGP6EVDI7UABQI).

## Why
Cubic chunks stream and subscribe only what is near in all three axes, which deep basements and tall buildings need.

## Consequences
- Skylight depends on unloaded chunks above; a per-column height summary the authority owns answers it (D-DN5S2O3ILYK6OQWP).
