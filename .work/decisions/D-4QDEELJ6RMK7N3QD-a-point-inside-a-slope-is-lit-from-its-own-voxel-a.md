---
status: accepted
date: 2026-12-23
read_if:
  - you change how terrain is lit, or the check that holds the drawn light to the core's
refs:
  - core/src/replica/check.rs#Surface
---

# D-4QDEELJ6RMK7N3QD A point inside a slope is lit from its own voxel, and a face on the lattice from the voxel in front

## Context
Terrain takes its light from the voxel in front of a face. A slope's points lie inside one open voxel, where in front has no meaning.

## Decision
The vertex stage knows all four rises, so it says in the triangle's flat bits whether the triangle is an interior, and which voxel it lies in. An interior is lit from the point itself; everything else as before.

## Why
Rounding a position would put a point near a side in the next voxel. Told, it cannot.

## Consequences
Carried light meets the raised top's layer in a step of at most one level. Blending the two layers would read twice as much, and is held back unless the owner sees the line.
