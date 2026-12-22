---
date: 2026-12-22
read_if:
  - you make a hot type or function generic over its store or allocator
  - you compare two builds for a difference of a few per cent
refs:
  - core/src/world/mesh/slopes.rs#Slopes
---

# L-5KQ76PJRGMZV5JKU A generic store on a hot function can cost an inlining, seen only in alternated pinned runs

## Observation
The slopes mesher, made generic over its store (the block or the heap), lost an inlining the compiler had made before: meshing marked ground went from 953 to 978 us at the median (2.6 %), and a hint on `Slopes::draw` brought it to 957. The before and after binaries alternated on one pinned core showed it; runs one after the other did not, as their spread was larger than the difference (task/worker-scratch, gpc21).

## Why it matters
A change that looks free in types can cost time in a hot function. Compare the two builds alternated and pinned before calling it free, and look first at what is no longer inlined.
