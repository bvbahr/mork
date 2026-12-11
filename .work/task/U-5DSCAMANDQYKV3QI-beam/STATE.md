---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'measured first: the per-pixel walk of a beam through its box, on the reference machine from the night viewpoints, its GPU time per beam with the own beam and with the most beams a test set carries; if walk-all misses the reference machine''s share (D-CBCY4M2MH23FPM7A) the call goes back to the owner with the numbers before the rest is built'
  - 'the cone tests pass: the walk in the box equal to the sim''s; turning in place, moving within a voxel, crossing voxels and chunks, late completion'
  - 'the cone job''s input tests pass: missing chunks and columns, contention with streaming'
  - '`the_flashlight_wielded_is_seen_by_every_client` passes'
  - the GPU never-darker check passes over night shots with the flashlight, own and watched, on near and coarse terrain
  - CI green on both jobs
  - 'perf: the occlusion''s GPU time per beam with the own beam and the most beams a test set carries; the beams'' boxes'' bytes and their upload a frame; the cone''s sim query in `bench`'
---

# task/beam

## Purpose
The flashlight, the slice's second carried light (slice/night criterion 4): a cone light in the core's sim light
model, wielded from the spawn kit's second slot, drawn by every client and never through a wall (the owner's
cone-shadows = walk-all, 2026-12-10).

## Scope
In: PLAN.md task 6. First the measurement of the per-pixel walk on the reference machine; then the cone light in
`core/src/world/light.rs` and `perceived`, the beam's pose and its opacity box built by cone jobs, `LightShape::Cone`
and its refusals, the flashlight in `mork.light-sources` and the spawn kit's second slot, cone lights in
`MorkLightSlots`, the beam drawn in `terrain.c` and `actors_render.c`, walked per pixel through its box.
Out: the night frame run and its budget judgement (task 7); D-ZS43UVPNS5JBWJAV's amendment, which is the lead's from
what this task measures; perception (slice 12).

## Context & constraints
slice/night DESIGN.md part 4 (the model, the pose and box, the cone job's inputs, cone-shadows), Storage and API, Risks
("the per-pixel walk's cost"). The owner's cone-shadows answer is walk-all, its cost measured first: a miss of the
reference machine's share (terrain and its shadows 7 ms, GPU 14 ms at p99) returns the call with the numbers. Measured
runs go through `mise run deploy`; the reference machine's numbers only (D-RU5OXNOXJ2EKDEIZ).

## Next
Measure the walk on the reference machine: a probe build of the terrain stage walking beams from the camera through
an open box, against the same build without, on the night set's viewpoints.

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
