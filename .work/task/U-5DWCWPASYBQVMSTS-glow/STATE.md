---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - a carried point light floods a grid from its carrier's eye voxel (with pooled copies for coarse steps) and an actor light covers a body's voxels; the flood equivalence, wall, pooled-copies and actor-light tests pass
  - the core keeps MAX_ACTORS light slots in the session block, filled by worker jobs with fixed inputs and whole publication; the slot tests PLAN §3 lists pass (late and out-of-order completion, a carrier moving, a wall placed, an actor replaced or gone, a release, remote_actors full, a carrier outside the frustum)
  - the client mirrors the slots to the GPU and its terrain and actors are never darker than without them (the CPU never-darker test over fine and coarse faces and actors' bodies); by day a glowstick adds light only where it is brighter than the sky; actors in a cave are as dark as the cave
  - no heap across steady pumps while carriers move, nor across a load, a release and the workers' completions; the session footprint counts the slots; the C API test reads the slots and their bounds
  - shots by night with and without the glowstick, an actor in the cave among them, linked through dert; the perf line PLAN §3 asks for, measured on the reference machine; CI green on both jobs
---

# task/glow

## Purpose
Night task 3 (slice/night PLAN §3, DESIGN part 3), a tracer: the wielded glowstick lights the dark around its carrier on every client, and actors are lit where they stand.

## Scope
In: one generic flood (`world::light::Flood`) behind the chunk neighbourhood and an actor's box; the point light's grid (29 a side) with a copy pooled per coarse step, and the actor light, from one box per actor; MAX_ACTORS light slots in the session block, filled by worker jobs (Task kind 3) and published whole on the API thread; `mork_core_light_slots` and `_taken`, actor rows' actor light, item lights in the content the core hands the client; the client's slot mirror on the GPU and the terrain and actor shaders reading it; the night shots and the PLAN §3 perf line on rob1.
Out: carried light on the server (perception reads none yet); lights other than the point shape; binning the shader's light loop by tile unless the perf line shows it (backlog if not); sprinting by light, mobs drawn to it.

## Context & constraints
- Built on task/kit (the wielded item on the wire and in MorkView, the glowstick at level 8, #62ff81); kit's branch may still move after its review and is merged when the lead says.
- Static allocation (D-PSG42SGCEEZ762OS): slots, their buffers and the box each worker lights in are sized once; nothing allocates across pumps.
- Light model D-DN5S2O3ILYK6OQWP: a carried light is block light at its level from the eye voxel; it must light as a lamp of that level does, and the picture is never darker than the sim.
- An actor's box is 37 voxels a side (a body of up to 9 voxels, 4 m, and 14 around), so a job reads up to 4×4×4 chunks and 4×4 columns, not the 27 and 9 of a mesh job: the bestiary's 2.2 m kind does not fit a 33-voxel box. A question for the owner in the report.
- Shared host: `mise run check` before commits, the suite in one foreground shell; rob1 runs through the deploy lock, interleaved with main.


## Next
Step 3: the C API (item lights in the client's content, the light frame fed from the actors' events, mork_core_light_slots and _taken, actor rows' actor light, lighting timing) and its test

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: world::light tests a_carried_light_lights_as_a_lamp_of_its_level_at_its_eye (levels 14, 8, 1 against a lamp-lit LightVolume), a_wall_stops_a_carried_light_and_an_eye_in_rock_lights_nothing, each_pooled_copy_holds_the_brightest_of_its_cells, an_actor_is_lit_by_the_brightest_light_over_its_body pass; all 53 core world tests pass
- Criterion 2 (core): replica tests a_carried_light_is_published_whole_and_follows_its_carrier (publication whole, buffer flip, put away at once, pins given back), a_block_placed_beside_a_carried_light_casts_its_shadow (wall placed), a_light_job_done_late_is_published_only_for_the_actor_it_was_for (late completion, actor replaced and gone, every one of LIGHT_SLOTS actors lit, release with jobs under way); session footprint test counts the light slots; core lib 312 pass
- Lead's review of task/kit: wielded is unchecked on the wire; ItemsContent::wielded_light takes a number past the kinds held as an empty hand, never indexing out of range (items test a_wielded_number_past_the_kinds_held_lights_as_an_empty_hand: 0, unlit, 3, 200, 255 give none); step 3 must look item lights up only through it

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: mesh_job::bench A/B on rob1, main against the generic Flood<N> the chunk neighbourhood now floods with, before the branch lands
- [ ] backlog: a no-heap test across steady light pumps, a load and a release (criterion 4), with the C API's slot reads
- [ ] process: the unit is too big for one coder pass; split at step 2: the core (flood, slots, jobs) here, the C API, the client's GPU mirror and shaders, shots and the rob1 perf line in a follow-up task

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 Step 1: generic Flood, ActorBox with the carried grid, pooled copies and actor light, and their tests
- 2026-12-10 Step 2: LIGHT_SLOTS slots in the session block, Task::Light jobs, publication on the API thread, slot tests
- 2026-12-10 Suite at 72412b54: rust tests 653/658 and 655/658 under load 22-25, every failure a server world timing test that passes alone; client and unit steps linux and asan pass; wielded_light bounds the item lookup
