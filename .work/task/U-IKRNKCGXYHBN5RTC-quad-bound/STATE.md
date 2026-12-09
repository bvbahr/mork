---
phase: finalize
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - MAX_QUADS is the most quads shows lets a chunk's mesh have, or the mesher refuses past it, with the reason in the code
  - a test meshes a two-block non-opaque checkerboard and the worker scratch does not grow after the freeze
  - CI green
---

# task/quad-bound

## Purpose
Make MAX_QUADS the true most quads a chunk's mesh can have, so the worker scratch sized from it never grows after the freeze (D-PSG42SGCEEZ762OS).

## Scope
In: the bound in core/src/world/mesh.rs, its reason, and a test meshing a two-block see-through checkerboard.
Out: the session's page pool (sized from the view distance, D-F63WDL4UOI764WSK, untouched by this bound).

## Context & constraints
Only the worker scratch (`quads`, `pages` in core/src/workers.rs) is sized from MAX_QUADS; no client slot is. Chunks are 16 cubed (D-BRJGP6EVDI7UABQI), so VOLUME * 6 quads at 12 bytes is 288 KiB a worker, up from 144 KiB. Sizing beats a cap: the guarantee stays static and no chunk content can build loses its mesh.

### Origin
Promoted from backlog: B-USS3MLIA5ORCPZGJ MAX_QUADS is not the most quads a chunk's mesh can have

### Why
core/src/world/mesh.rs states MAX_QUADS as a checkerboard's VOLUME / 2 * 6, but `shows` keeps a face between two different non-opaque blocks, so a checkerboard of two such blocks shows every face of every block, twice that. The worker scratch is sized from it (core/src/workers.rs), so such a chunk grows a Vec after the freeze, against D-PSG42SGCEEZ762OS, and content can build one.

### Notes
From the overarching review of 2026-12-08 (part 4). Size the bound for the worst case `shows` allows, or make the mesher refuse past it; test with a two-block checkerboard.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- bound: MAX_QUADS = VOLUME * 6 in core/src/world/mesh.rs, its doc giving the worst case `shows` allows and why a bound, not a cap; rg finds no other statement of it in core, client or the docs.
- test: `a_checkerboard_of_two_see_through_blocks_meshes_to_the_bound_within_its_capacity` meshes a glass/lamp checkerboard into a Vec sized as the worker scratch: exactly MAX_QUADS quads, coarse levels no more, pointer and capacity unchanged. Under the old bound it fails (24576 quads against 12288). Targeted local run: 6 of 6 mesh tests pass.
- CI: run 48220164203 on roobie/mork at 9e413b3, linux and windows green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 MAX_QUADS sized to VOLUME * 6, with the checkerboard test
- 2026-12-09 phase execute → finalize
