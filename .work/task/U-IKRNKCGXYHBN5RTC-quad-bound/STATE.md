---
phase: execute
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
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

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
