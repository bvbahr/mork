---
date: 2026-12-13
read_if:
  - changing how coarse terrain cells are lit or meshed
  - a bright patch on terrain that vanishes up close
refs:
  - core/src/world/mesh.rs#face_light
---

# L-G56MHJOWLCUEHUWH Pooling a coarse cell's light across an opaque barrier carries indoor light onto the outside face

## Observation
A coarse cell stands for several voxels, and a one-voxel roof or wall often shares its cell with the lit room behind it. Lighting the cell's face from the whole cell let a lamp indoors show as a bright patch on the roof from afar, which vanished once the fine mesh took over up close (owner's drop, 2026-12-13).

## Why it matters
A coarse level must never show light that the fine level hides: the switch between levels then reads as a glitch. Any per-cell summary (light, colour, occupancy) that ignores opaque barriers inside the cell can leak the same way. It stops mattering only if coarse cells stop spanning a barrier and the space behind it.
