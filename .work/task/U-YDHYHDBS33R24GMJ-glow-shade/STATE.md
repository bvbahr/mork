---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the client mirrors the light slots to the GPU through a staging buffer, copying changed slots only, and its terrain and actor shaders combine carried lights with the sky and block light channel by channel, adding no vector varying to terrain's fragment stage (L-Q3SNOLQFDSZW5XB5)
  - the CPU never-darker test over fine and coarse faces and actors' bodies passes; by day a glowstick adds light only where brighter than the sky; actors in a cave are as dark as the cave
  - no heap across steady pumps while carriers move, nor across a load, a release and the workers' completions
  - shots by night with and without the glowstick, an actor in a cave among them, linked through dert; PLAN §3's perf line measured on the reference machine, interleaved with main (L-OKVYIDJNZLCOUX5O), the light jobs' worker share with carriers walking among it; CI green on both jobs
---

# task/glow-shade

## Purpose
Night task 3's drawing (slice/night PLAN §3): split from task/glow-draw U-RPLKHXZCGF4SVGVI at its criterion 2, as that unit stopped at the C API over the light slots. The client draws terrain and actors lit by the carried lights the core fills.

## Scope
In: a coarse face's level in quad word 1; the client's GPU mirror of the light slots (a storage buffer filled through a staging buffer, changed slots only) and the terrain and actor shaders lit by them; the CPU never-darker test over fine and coarse faces and actors' bodies; the no-heap test with carriers moving, a load, a release and completions; night shots in software; PLAN §3's perf line on the reference machine.
Out: the C API over the slots (task/glow-draw, criterion 1); the GPU never-darker check (task 5); cone lights (tasks 4 and 6); the night frame run (task 7); carried light on the server.

## Context & constraints
- Starts at task/glow-draw's tip (36b09ba4, the C API over the light slots, unmerged): `mork_core_light_slots`, `_taken`, `MorkLightSlots`, each actor row's `MorkActorLight`.
- A vector varying in terrain's fragment stage cost about 0.5 ms on the reference machine (L-Q3SNOLQFDSZW5XB5): the world voxel is rebuilt from `v_seen` and the eye's offset, and a coarse face's level rides in `v_block`'s free bits.
- Static allocation (D-PSG42SGCEEZ762OS): the GPU mirror and its staging are sized at renderer init.
- The owner's calls on drive-calls/2026-12-10-glow are built on their first options until answered.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Review 1's fixes are in (M1, S1 to S4, N1, N3, N4). Left of criterion 4: the cave shots on the fixed shaders, then PLAN §3's perf line on the reference machine, interleaved with main (the standing frame run, one carrier; walkers, seven carriers walking in view), then the suite's time.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Carried from task/glow (merged 716e4523): a light job costs about 0.8 ms of worker CPU with a carried light and 0.5 ms without (deb15 under load, release build, the replica's `light_job_cost` test); a slot is relit when its carrier crosses a voxel. The perf criterion measures both on the reference machine.
- Criterion 1, the GPU mirror and the shaders: a coarse quad says its step in quad word 1's bits 24 to 31 (`mesh.rs` `Quad::level`, held by `a_quad_keeps_what_it_was_made_of` and by every mesh the coarse tests make). `client/src/carried.c` mirrors the slots in one storage buffer sized for all 31 at init (876,556 bytes, and its staging), copying only the slots `changed & live` names and taking them through `sequence`; each frame lists the slots whose grid, grown by the coarsest pooled cell, meets the frustum, corners relative to the camera's chunk, as a fragment uniform block. Terrain's fragment stage rebuilds the voxel from `v_seen` and the camera's offset and reads the step from `v_block`'s high bits: no varying added; a fine face takes the brighter of the grid's voxel in front and the bilinear blend of the four in front, a coarse face the brighter of the cells pooled at its step that it and the voxels in front lie in; a point on the edge between two squares takes the voxels in front of both (review 1, S1: rounding there could light a seam from the neighbour in front alone); the hue is gathered over every source (`carried_tint`), and where no carried light reaches the picture is the same code path as before. Actors take a per-instance sky and block level (`MorkActorsView::lights`) and the carried lights at the fragment's voxel (the brighter of the voxel and the trilinear blend). Shot in software (llvmpipe) by `scripts/glow.sh glow`: the watched doll and its pad lit green by night.
- Criterion 2, never darker on the CPU (`mesh.rs` tests, 0.4 s together in a debug build): `a_face_a_carried_light_reaches_is_no_darker_than_its_grid_in_front_of_it` draws three grids of levels that jump, pooled, over every quad of the three scenes at every step, at 25 points of each unit square or cell, its edges (0 and 1) among them, by a Rust copy of terrain.c's `carried_light` (the margin skip and the bytes unpacked from the shaders' words included), and finds each point no darker than the grid's voxel in front of it, or than any voxel of the cells a coarse face and the cell in front of it hold; it fails when the copy drops the voxel in front from the fine rule, the own cell from the coarse one, or the seam's voxels (the review's S1 case, at a square's edge). `the_copies_stand_for_the_shaders_as_they_are_written` holds each copy to its source: it `include_str!`s terrain.c, actors_render.c, carried.h and sky.h and finds there, verbatim, every GLSL line the copy beside it stands for (review 1, M1). `an_actor_is_drawn_no_darker_than_a_carried_light_lights_the_voxel_it_shows` does the same for actors_render.c's `carried_at_point`, its `[0, SIDE)` skip included, at 20,000 points. `the_sources_are_gathered_channel_by_channel_and_a_dimmer_one_adds_nothing` copies `carried_tint` under four curves: each source is drawn no darker in any channel than alone, a carried light no brighter than white light there changes nothing (by day under white sky light, so a glowstick adds light only where it is brighter), a brighter one shows, and no light draws black (an actor in an unlit cave is as dark as it).
- Criterion 3, no heap: `server/tests/night.rs`'s `a_watchers_frames_allocate_nothing_while_a_carrier_walks_across_a_load_and_a_release` (the binary now counts allocations) counts a watcher's frames as the C client calls them (a pump, the actors' frame and their view read, the slots read and taken, `ScriptedClient::light_frame`), and the stream's want and unwant of the chunk, while a carrier walks to and fro four times and its light is relit (21 publications), while the chunk it stands in is loaded into its box, relit with it, and let go, and across the session's release: 0 allocations, the control counted. About 4 s alone on deb15; the night binary's seven tests 5.2 s together. The replica's `the_light_slots_allocate_nothing_across_steady_pumps_a_load_and_a_release` (task/glow) holds the same under the C API, the box test the worker's side; the C mirror's GPU buffers are made at init (`carried_init`), and its one heap allocation is `actors_render_init`'s calloc of the actors renderer's levels. C `static_assert`s in carried.c hold the shaders' assumptions of two coarse steps, of pooled edges 2 and 4, and of a chunk edge they divide (review 1, S4).
- Criterion 4, shots (software, llvmpipe, deb15): `scripts/glow.sh glow` and `glow-unlit`, the watched doll on doll-grounded's pad at midnight from two viewpoints. With the glowstick the pad around it and the doll are lit green and fade over a few metres; without it both are in moonlight alone, the rest of each picture alike. The actor in a cave is not yet shot.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: memory outside every footprint: each worker holds an `ActorBox` (`core/src/workers.rs`, sized by `ACTOR_BOX_SIDE`) on the heap, made at start; the GPU holds the slots' storage buffer and its staging, 876,556 bytes each, made at the renderer's init; the actors renderer a float pair a row (`ActorLightLevels`). Timings on the reference machine pending (criterion 4).
- [ ] learning: a C string literal over 4095 bytes is outside C99's minimum (`-Woverlength-strings`), so a fragment stage that grows past it is joined from parts at init (`carried_shader`), into a static buffer.
- [ ] process: deb15's /home filled (cargo: no space left) with 71 GB of build folders whose checkouts were gone; `mise run prune-builds --remove` freed them. Pruning could run on a schedule, or the build could say so when the disk is nearly full.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
