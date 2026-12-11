---
date: 2026-12-11
read_if:
  - you judge per-pixel data a world stage writes
  - a check run reads a pixel outside what is held or on open air
refs:
  - core/src/replica/check.rs#judge
---

# L-AGHWREHTL34TKUEY A face seen edge-on under llvmpipe carries a point and light extrapolated along its line

## Observation
Under llvmpipe a face whose plane passes through the eye still got fragments, with its corners' point and light extrapolated anywhere along its line: glow-cave's "above" viewpoint, its eye on a voxel boundary, gave two pixels drawn at level 0 on open air lit 2.

## Why it matters
A check judging the point and light a fragment carries cannot trust either on a face seen edge-on; such a sample is skipped and counted, not judged. A viewpoint whose eye sits exactly on a voxel boundary shows it most readily.
