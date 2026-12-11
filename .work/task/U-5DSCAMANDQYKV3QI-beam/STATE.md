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
Carry out core-then-measure: build the beam's core part now (the box's layout open to a coarse level); make the walk cheaper (a coarse level of the box, open air crossed a block at a step, the walk's answer kept equal to the sim's and tested), and measure it on real boxes on the reference machine against terrain's 7 ms with a beam beside a glowstick. The flashlight stays out of the base content and the spawn kit until the call comes back with the numbers.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1, the walk measured first (2026-12-11), on the reference machine through `mise run deploy
  U-5DSCAMANDQYKV3QI frame` (AMD VERDE, radeonsi, Mesa 25.0.7; powersave; run lock held; other processes 0.5 to 1.2 %;
  every run valid, exit 0). A probe build, not kept (gpc21:/scratch/agent1/mork/U-5DSCAMANDQYKV3QI-probe.patch, on
  ec3a48fe): the terrain fragment stage walks `BEAM_PROBE_BEAMS` beams from the camera's eye along its forward, the
  design's cone (30° half angle, 20 m = 40 voxels, level 15 falling to 0), each through an open box of its own (83 a
  side, a bit a voxel, a storage read a voxel visited, an Amanatides-Woo walk capped at 80 steps), each beam's eye a
  hundredth of a voxel from the last so its set-up is not shared. The standing frame run (base set, the standing
  viewpoints that `content/sets/night.jsonnet` uses too, at the budget's 128 m view distance) stood in for task 7's
  night run. Two interleaved rounds, 0, 1 and 7 beams; p99 / mean in ms (logs:
  gpc21:/scratch/agent1/mork/U-5DSCAMANDQYKV3QI-runs/<b0|b1|b7>-<r1|r2>):
  - 0 beams: terrain 4.10-4.16 / 3.40 and 4.10-4.14 / 3.37; GPU 6.78-6.85 / 5.46 and 5.43.
  - 1 beam: terrain 7.42-7.49 / 4.45 and 7.62-7.68 / 4.52; GPU 9.73-9.86 / 6.50 and 9.86-9.98 / 6.58.
  - 7 beams: terrain 31.7-32.0 / 8.47 and 32.3-32.5 / 8.53; GPU 34.8-35.3 / 10.56 and 10.61; frame interval mean 19.5
    ms (frames missed).
  - Per beam that covers much of the view: at least 3.3 to 3.6 ms of terrain p99, about 4 ms each with seven over one
    another. Actors' GPU unchanged (0.69 p99): the probe walks terrain only.
  - How far from the shipped walk: open boxes, so hidden faces walk their full length (dearer); seven beams on the same
    pixels (the worst overlap); no actors' pass, no edge margin, no outward soft edge, a fixed count (cheaper). A
    visible face's walk is the length a real box's would be.
  - Verdict: walk-all misses terrain's 7 ms share with the own beam alone and the GPU's 14 ms with seven. The owner's
    call returns with the numbers: sheet drive-calls/2026-12-11-beam (`dert check` sound), its recommendation checked
    by pi (anthropic/claude-fable-5-2; findings gpc21:/scratch/agent1/mork/U-5DSCAMANDQYKV3QI-sheet-check.txt, all
    applied to the sheet).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: on the reference machine a per-pixel voxel walk of a flashlight's cone (20 m, one storage read a voxel)
  costs terrain about 3.3 to 3.6 ms at p99 for one beam covering much of the view and about 4 ms a beam with seven:
  three times the spike's shadow pass for the whole view, so a plain per-pixel walk does not fit beside terrain.
- [ ] perf: done, the walk's GPU cost per beam on the reference machine (Evidence); not done, the rest of the line
  (boxes' bytes and upload, the cone's sim query in `bench`, the shipped occlusion) waits on the owner's answer.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 walk-all measured on the reference machine (frame run, 0/1/7 beams, two rounds): one beam terrain p99 7.42-7.68 ms of 7, seven beams GPU p99 34.8-35.3 of 14; misses, gated awaiting owner (drive-calls/2026-12-11-beam)
- 2026-12-11 owner (sheet beam, beam-walk): core-then-measure
- 2026-12-11 the cone light in the core (`world::cone`): the model, `LightShape::Cone` and its refusals, the opacity box with a coarse level a bit a 4-voxel block, its walk crossing a clear block in one move, tested equal to the world's walk
- 2026-12-11 the beam in the replica (`replica::beams`): its pose told with the frame, its box built by cone jobs (two out at most, two buffers a light slot) around the eye's voxel and published with it; tested turning in place, moving within and across voxels, a late box dropped, a third beam waiting
- 2026-12-11 the beam drawn: `mork_core_beams` (pose and box a slot, boxes new with the light slots' changes), the client's mirror of the boxes (`client/src/beams.c`) and the terrain's walk through them, ported from `OpacityBox::walk`; the measurement's set (`content/sets/beam.jsonnet`, the flashlight in the kit's second slot, not base's) and runs (`frame-beam`, `frame-beam-glow`)
