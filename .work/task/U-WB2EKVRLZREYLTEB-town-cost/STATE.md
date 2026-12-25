---
phase: execute
parent: U-TGB6SMWI4JWUHT5V
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - A town of the drawn buildings, as bare blocks with their rooms, stands in the real client on the reference machine, and its terrain and sky at p99, its quads, pages and uploads are measured from the street and from above
  - 'It is written down what gives way, and by how much, if terrain and sky take more than their 7 ms: the density, the kinds, or how walls are drawn'
---

# task/town-cost

## Purpose
Find out whether a town of buildings with rooms fits the frame, before anybody draws plans, roofs and trim for it. It is the one figure that can overturn all of them.

## Scope
In:
- a trial, never merged: the first five kinds as blocks of today, walls, floors, rooms and stairs, with roofs of whole blocks, set as densely as the buildings' design has a town
- the settings the game ships and the view the budgets are measured in; standing in a street, walking through the middle, and from above
- if it misses: the same town thinner, and with walls drawn more cheaply, to see which gives how much

Out:
- covers, finish, cracks, the new light, plants and crowds: each has its own measurement, and the whole is measured together before buildings are built in earnest
- the plans' format (task/building-plans)

## Context & constraints
- Terrain and sky have 7 ms of the GPU's frame at p99 on the reference machine (D-CBCY4M2MH23FPM7A). Today's measured view takes 4.35 to 4.42 and the shipped one 6.72.
- **Disproof (written before measuring):**
  - **Measured settings** (`content/measured/reference-machine.ts`: 128 m H / 48 m V, coarse rings at 48 m and 96 m, 1280×720 unsynced): if terrain and sky (`gpu-terrain`) exceed **7.0 ms at p99** at any viewpoint on the reference machine, a town as drawn does not fit.
  - **Shipped settings** (`content/local/view_distance.ts`: 128 m H / 96 m V, coarse rings at 72 m and 96 m, 1280×720 unsynced): the same **7.0 ms p99** disproof bound, reported apart from the measured settings.
  - Staying under 7.0 ms says only that bare blocks fit: cracks, new light, wall finish and plants want room in the same 7.0 ms.
- The shelf's `building-kinds/plans.rs` lays the kinds as voxels. Its town has 69 buildings and not 72, and its figure of 151,584 faces counts whole buildings by their middles.
- The ground may be flat: what is asked is the cost of the buildings.
- All four variants (`full` 72 buildings, `flat` empty ground, `half` 36 buildings, `ext48` full town with rooms only within 48 m) are switched in content in one build (L-FXJDTYU3CTE6LPPL). Viewpoints: `street-day`, `street-night`, `walk` (runner's pace 5 m/s through the core), `roof` (tall `block_5` flat roof), `outside` (whole town in view). Each static shot measures over a `measure` window (`view_distance_resident == view_distance_meshed == view_distance_chunks` at open and close); `walk` waits on `--settle` (near + coarse meshed and live replay) before clearing timings and walking.

## Next
A coder builds the trial from main and measures it on the reference machine, once mork-lead-1 says it is free.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
