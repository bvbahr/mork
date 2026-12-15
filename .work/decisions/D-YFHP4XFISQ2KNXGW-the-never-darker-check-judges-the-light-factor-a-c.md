---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you change what the never-darker check judges
  - you change how a world stage builds its light
  - you rely on the check to catch a darkened picture
refs:
  - client/src/light_check.h#LIGHT_CHECK_GLSL
  - core/src/replica/check.rs#LightCheck
  - core/src/replica/check.rs#EDGE_MARGIN
---

# D-YFHP4XFISQ2KNXGW The never-darker check judges the light factor a check run builds apart, and runs that do not check draw the fused product

## Context
D-DN5S2O3ILYK6OQWP promises a picture never darker than the sim, and only a CPU test of mesh corners stood behind it: a shader or a driver that darkens passed. task/check brought back a check on the GPU, in check runs only, and had to choose what value of a pixel it holds to the sim's light, and what a run that does not check pays for it.

## Decision
- The check judges the light factor a pixel's colour is built from, before the albedo, the shading by facing and occlusion and the fog, read back as linear brightness and inverted through the light curve to a level; a fine face is held to the voxel in front of it and a coarse face to the brighter of its two open voxels, and a point within a hundredth of a voxel of two sides, or on a side seen edge-on, is skipped and counted.
- Only a check run builds that factor apart: a run that does not check draws from one fused product with no such factor, the same product terrain draws without a check.

## Why
- The factor is what the sim's light becomes on screen; the albedo and the shading are content's, which make a dark stone dark without darkening the light, so judging the colour would fail honest pictures.
- A coarse face's static sky and block light samples its front cell and the open voxels of its own cell reached from the face without crossing an opaque block (L-G56MHJOWLCUEHUWH; carried light pooling remains B-2UCBQM7BGHF5YQMI), so the two immediately adjoining open voxels are still reached without crossing an opaque block and holding the face to the brighter of them catches a wrongly dark picture that misses the brighter side; a fine face is one voxel's side, where the open voxel in front is what shows.
- A level inverted from the factor is the sim's unit, so the oracle compares like with like and stays the core's rule (D-WAITJHUJJGGWCIPM).
- A split product in runs that do not check cost the reference machine 0.13 ms of terrain GPU time for the same picture (L-PVU7ITZVPDPI4CKO); the fused form costs the GPU nothing, so the check's shader is free outside check runs. The frame thread's CPU outside check runs is not shown unchanged: its mean sits about 0.04 ms over the merge base's, inside its spread (B-XOSUYHHCYGKILRNI, not pursued: the shader-only comparison suggests run variation, without establishing the cause).

## Consequences
- What is built from the factor after it (albedo, shading, fog, the blit, the driver's colour path) is not judged; the darkening on purpose (`--check-darken`) proves the readback and the judging, not that.
- The product of a run that does not check is not judged either: a fault in its `lit_surface` alone passes every check, until a guard holds a check run's colour shot against one from a run that does not check (B-SNPNB7R6DVM4DI5W, not pursued).
