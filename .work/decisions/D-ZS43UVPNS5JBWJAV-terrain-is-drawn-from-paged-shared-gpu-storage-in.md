---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you change how chunks are meshed, uploaded or drawn
  - you add a shadow-casting light or a render pass
  - you change the terrain shader, or add a block with holes in its faces
refs:
  - client/src/terrain.c#terrain_init
  - client/src/terrain.c#terrain_cull
  - client/src/beams.h#BEAMS_GLSL_LIGHT
  - client/src/crack_pattern.h#CRACK_VARIANTS
---

# D-ZS43UVPNS5JBWJAV Terrain is drawn from paged shared GPU storage in one draw, camera-relative, with every beam occluded by a walk

## Context
The chunk-light spike drew a streamed 16³ world with sky and block light on an RTX 3080 Ti, the owner's Iris Xe laptop and the reference machine's Radeon HD 8890M, all headless.

## Decision
- Chunk meshes live in fixed-size pages of one shared GPU buffer; the visible pages are drawn in one draw call (of each, the runs that may face the eye, D-ZNEPML7YU2PGJMU4).
- Faces with holes cut in them, today the ladders', have pages of their own, drawn in a second call by a second pipeline of the same shader. The first can never discard a fragment, checked on the assembled shader when the client starts.
- Chunks that hold a damaged block have their runs listed apart and drawn by a third pipeline, in place of the plain one and not over it, and only while there is one. It reads how far each block has cracked from a small grid a chunk, and the lines from a texture made once at start. The ladders' pipeline always reads the grid, an empty one where nothing is damaged, sooner than a fourth pipeline for few pixels.
- Vertices are relative to the camera's chunk, so precision holds far from the origin (D-NSOU4ADVCOQXUYOB).
- Every beam is occluded by a per-pixel walk through its box of opaque voxels in the one terrain draw, with no shadow pass; carried point lights do not cast shadows, until a measured need.

## Why
- Draw calls and buffer binds cost CPU on every driver, and the old GPUs we must run on are the ones that pay most; paging keeps uploads small and the draw count flat however many chunks load.
- A shader that may discard keeps the GPU from writing depth before it shades, for every fragment it draws. With the ladders in the one draw all terrain cost 11 to 16 % more at p99 on the reference machine, no ladder in sight. It was found only after it was in: a change to the terrain shader is measured there (`gpu-terrain`) before it merges.
- A crack's stage changes while a block is being hit, so cracks are kept out of the meshes: each new stage would otherwise make a chunk's mesh again. Terrain without cracks, the ladders apart, pays nothing for them, and a view full of them 0.5 ms on the reference machine. Working the lines out in the shader took that view from 3.2 ms to 10.4, over the whole terrain share, which is why they are looked up.
- Camera-relative positions keep f32 exact in a horizontally unbounded world.
- A shadow pass costs a second draw of the visible world (1.1 ms on the reference machine, measured for the whole view). The walk is the sim's own (the cone's voxel walk), so a beam never lights through a wall the sim sees, coarse terrain included, where a shadow map of the coarse meshes would shadow more than the voxels do. Ordinary scenes and the own beam stay held to the terrain share; the many-beam `frame-beams` round carries the owner's scoped exception in D-CBCY4M2MH23FPM7A (`tools/harness/trials.json`).

## Consequences
- The page pool is freed by unloading (D-KFVSEX4SLQPSYIIH) and its size derived from the view distance (D-ZNEPML7YU2PGJMU4); a mesh that finds no free page is counted, and made again once pages are given back (`wake_out_of_pages`).
- On the reference machine's Radeon the spike's view distance drew about 1.2M quad slots at 28.9 ms, 9.5 ms once culled (L-GD2FKL5WRNUN7H5R; the spike's own 6.4 ms took another GPU), so distant terrain needed reducing before a 60 Hz budget held there; coarse far meshes and runs that face away do it (D-ZNEPML7YU2PGJMU4).
