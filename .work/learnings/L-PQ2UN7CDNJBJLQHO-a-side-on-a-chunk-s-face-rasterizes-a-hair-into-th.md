---
date: 2026-12-11
read_if:
  - you map a drawn point back to a voxel or chunk
refs:
  - core/src/replica/check.rs#front_chunk
  - core/src/replica/check.rs#EDGE_MARGIN
---

# L-PQ2UN7CDNJBJLQHO A side on a chunk's face rasterizes a hair into the chunk behind it

## Observation
A side on a chunk's face, at the edge of what is held, had its rasterized point a hair past the face as often as not, in the chunk behind it, whose neighbourhood may not be held: the sky's horizon viewpoint gave one such pixel judged outside.

## Why it matters
A sample within the edge margin of a chunk's face is judged in the chunk on the eye's side of it, by the sign of the view along that axis, the one whose open voxel the side shows; sorting by the rounded point alone puts it in the wrong chunk at any angle.
