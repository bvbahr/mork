---
created: 2026-12-12
---

# B-MYNFBMIFAARMAJCS Compare the GPU beam walk with the sim at voxel boundaries

## Why
The f32 transcription in core/src/world/cone/tests.rs settles equal crossing times, not GPU arithmetic. GLSL comparisons differ from Walk::earlier's total order on signed zero and NaN; division and fusion can shift a crossing. At an inner edge the beam nudges along the normal alone, unlike carried_light.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
From U-5DSCAMANDQYKV3QI. Compare actual GPU visibility with the sim's lit voxels near faces, edges and tied crossings. Distinguish an arithmetic difference from the choice of endpoint and check both missing light and light through walls.
