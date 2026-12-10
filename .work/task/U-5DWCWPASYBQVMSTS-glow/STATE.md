---
phase: finalize
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - a carried point light floods a grid from its carrier's eye voxel (with pooled copies for coarse steps) and an actor light covers a body's voxels; the flood equivalence, wall, pooled-copies and actor-light tests pass
  - 'the core keeps MAX_ACTORS light slots in the session block, filled by worker jobs with fixed inputs and whole publication; the slot tests pass: late completion, out-of-order completion (a test of its own), a carrier moving, a wall placed, an actor replaced or gone, a release, remote_actors full (a test of its own)'
  - the session footprint counts the slots; the core allocates nothing across steady pumps with slots being relit, nor across a load, a release and the workers' completions
  - 'the mesh-job benchmark on rob1, main against task/glow interleaved, judged by the lead: the generic flood not shown slower, any gap inside the benchmark''s layout swing'
  - CI green on both jobs
---

# task/glow

## Purpose
Night task 3 (slice/night PLAN §3, DESIGN part 3), a tracer: the wielded glowstick lights the dark around its carrier on every client, and actors are lit where they stand.

## Scope
In (the core half): one generic flood (`world::light::Flood`) behind the chunk neighbourhood and an actor's box; the point light's grid (29 a side) with a copy pooled per coarse step, and the actor light, from one box per actor; MAX_ACTORS light slots in the session block, filled by worker jobs (Task kind 3) and published whole on the API thread; the bounded lookup of a wielded item's light; the mesh-job A/B on rob1.
Out: to task/glow-draw (U-RPLKHXZCGF4SVGVI): the C API (`mork_core_light_slots` and `_taken`, actor rows' actor light, item lights in the client's content, the light frame fed from the actors' events) and its test, the client's slot mirror on the GPU and the shaders, the never-darker test, a carrier outside the frustum, the night shots and the PLAN §3 perf line. Not in either: carried light on the server; lights other than the point shape; sprinting by light, mobs drawn to it.

## Context & constraints
- Built on task/kit (the wielded item on the wire and in MorkView, the glowstick at level 8, #62ff81); kit's branch may still move after its review and is merged when the lead says.
- Static allocation (D-PSG42SGCEEZ762OS): slots, their buffers and the box each worker lights in are sized once; nothing allocates across pumps.
- Light model D-DN5S2O3ILYK6OQWP: a carried light is block light at its level from the eye voxel; it must light as a lamp of that level does, and the picture is never darker than the sim.
- An actor's box is 37 voxels a side (a body of up to 9 voxels, 4 m, and 14 around), so a job reads up to 4×4×4 chunks and 4×4 columns, not the 27 and 9 of a mesh job: the bestiary's 2.2 m kind does not fit a 33-voxel box. A question for the owner in the report.
- Shared host: `mise run check` before commits, the suite in one foreground shell; rob1 runs through the deploy lock, interleaved with main.


## Next
The suite on the fixes; the lead's review and merge; a fresh CI run

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: world::light tests a_carried_light_lights_as_a_lamp_of_its_level_at_its_eye (levels 14, 8, 1 against a lamp-lit LightVolume), a_wall_stops_a_carried_light_and_an_eye_in_rock_lights_nothing, each_pooled_copy_holds_the_brightest_of_its_cells, an_actor_is_lit_by_the_brightest_light_over_its_body pass; all 53 core world tests pass
- Criterion 2 (core): replica tests a_carried_light_is_published_whole_and_follows_its_carrier (publication whole, buffer flip, put away at once, pins given back), a_block_placed_beside_a_carried_light_casts_its_shadow (wall placed), a_light_job_done_late_is_published_only_for_the_actor_it_was_for (late completion, actor replaced and gone); every one of LIGHT_SLOTS actors lit and a release with jobs under way are the full-frame test's (below); session footprint test counts the light slots
- Lead's review of task/kit: wielded is unchecked on the wire; ItemsContent::wielded_light takes a number past the kinds held as an empty hand, never indexing out of range (items test a_wielded_number_past_the_kinds_held_lights_as_an_empty_hand: 0, unlit, 3, 200, 255 give none); step 3 must look item lights up only through it
- Slot tests of their own: jobs_done_out_of_order_each_publish_their_own_actor_s_light (the later job taken back first; each publishes its own slot, pins given back), a_full_frame_lights_every_actor_and_the_next_full_frame_takes_the_slots_of_those_gone (LIGHT_SLOTS = MAX_ACTORS actors lit, one past the count not told of, a full frame of others takes the slots of those gone, release with jobs under way). No heap: the_light_slots_allocate_nothing_across_steady_pumps_a_load_and_a_release (API thread: 12 relit steps, a chunk loaded into the box and let go, the carrier leaving, the session's release with completions taken back: 0 allocations; checked to fail on one) and world::light a_light_job_s_box_allocates_nothing_once_made (the worker's flood, actor light and carried grid: 0)
- Mesh-job A/B on the reference machine (mise run deploy U-5DWCWPASYBQVMSTS world --ignored --exact mesh_job::bench; 1014 jobs a pass, 4 passes, thread CPU), main f5b14522 against task/glow 5f609431, order main, branch, branch, main, main, branch, branch, main, main, branch; all ten valid (others 0.2-0.6 % of the CPU, governor powersave), none void. p50/p99/mean us, main then branch: runs 1-2 941/1236/870 vs 893/1190/838; 3-4 894/1193/838 (branch) vs 939/1243/870 (main); 5-6 940/1238/870 vs 893/1189/839; 7-8 894/1191/839 (branch) vs 937/1243/868 (main); 9-10 939/1274/872 vs 892/1188/835. Main p50 937-941, branch 892-894: the generic flood is 5 % faster, beyond a spread of 4 us. An extra run picked up main a2437ca4 (task/kit merged) by mistake: 866/1157/802, faster than both, so the bench moves with code outside the mesh job (layout); kept as void for the A/B and repeated pinned to f5b14522 (run 9). Logs: the scratchpad's U-5DWCWPASYBQVMSTS/ab-*.txt and MORK_OUT/deploy/U-5DWCWPASYBQVMSTS-*/world
- Mesh-job A/B after the merge, main 600c3aee against task/glow 85133d10, same run, order main, branch, branch, main; all four valid (others 0.3-0.5 %), none void; p50/p99/mean us: main 869/1164/806 and 865/1154/801; branch 891/1188/835 and 895/1193/841. The branch is 3 % slower (p50 +26 us, spread 4 us): stopped there, untuned, for the lead. The branch's own numbers did not move with the merge (892-895 before and after); main's fell 8 % with task/kit, which changes no mesh-job code, so the mesh job's time moves with code outside it, as code layout would. Logs: the scratchpad's U-5DWCWPASYBQVMSTS/post-*.txt
- The A/B judged, accepted by the lead: the branch's own time held at 892-895 us across main's move, and main moved 8 % with task/kit, which touches no mesh code, so the 3 % after the merge is inside the benchmark's layout swing and the generic flood is not shown slower
- Review of 50eed167 fixed: (Must) an actor new to a full frame waits for the frame's end and takes the slot of one gone, so no named actor loses its slot: an_actor_new_to_a_full_frame_takes_the_slot_of_the_one_gone_and_moves_no_other (one light withdrawn, one job requested); a level past MAX_LIGHT is no actor to light (the same test); a job is tagged with its slot's tenancy, so one done for an actor that left and came back is an orphan: a_job_done_for_an_actor_that_left_and_came_back_is_not_published; MAX_BODY_VOXELS derived from content's MAX_BODY_METRES with a const assert; the counting allocator in lib.rs under cfg(test), with a control counting one allocation as one
- Merged to main as 716e4523 after CI 48503730947 (linux and windows green, non-drawn steps 103 of 105 s) and the full suite on the merged tree (665 of 669; four world timing tests failed at load 11-15 and passed one at a time). Review (fallback reviewer): one Must (the full-frame cascade) and six more, fixed in 76fde0b9.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: mesh_job::bench A/B on rob1, main against the generic Flood<N> the chunk neighbourhood now floods with, before the branch lands (done: Evidence, accepted by the lead)
- [x] perf (carried to task/glow-draw's perf criterion, U-RPLKHXZCGF4SVGVI): a light job's own cost, measured on deb15 only (replica test light_job_cost, release build, 400 steps of a carrier on the ground at the origin, the lighting histogram on the worker's thread CPU, deb15 at load 12-21 on 8 cores from other agents; two runs): with a carried light p50 808..815 us, p99 848..871, mean 804-813; actor light alone p50 500..507, p99 544..599, mean 503-506. Its measurement on the reference machine, while carriers walk as the held volume streams, is glow-draw's perf line (PLAN §3)
- [x] learning (L-OKVYIDJNZLCOUX5O): mesh_job::bench moves about 5-8 % with code outside the mesh job (layout: main fell 8 % with task/kit, which changes no mesh code, while task/glow held at 892-895 us), so a single A/B of it misleads; compare with interleaved runs and a third build when a gap is under about 10 %
- [x] process (dropped: splitting an oversized unit at a clean step is the process working): the unit was too big for one coder pass; split at step 2 into this core half and task/glow-draw (U-RPLKHXZCGF4SVGVI)

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 Step 1: generic Flood, ActorBox with the carried grid, pooled copies and actor light, and their tests
- 2026-12-10 Step 2: LIGHT_SLOTS slots in the session block, Task::Light jobs, publication on the API thread, slot tests
- 2026-12-10 Suite at 72412b54: rust tests 653/658 and 655/658 under load 22-25, every failure a server world timing test that passes alone; client and unit steps linux and asan pass; wielded_light bounds the item lookup
- 2026-12-10 Rescoped to the core half at the lead's word: steps 3 to 6 are task/glow-draw (U-RPLKHXZCGF4SVGVI); the frustum case, the C API test, the never-darker test, shots and the PLAN perf line go there
- 2026-12-10 Mesh-job A/B on the reference machine, ten valid runs: task/glow 5 % faster than main; main 600c3aee (task/kit merged) merged in
- 2026-12-10 Mesh-job A/B after the merge: branch 3 % slower than main 600c3aee in four valid runs; stopped for the lead, untuned
- 2026-12-10 Suite at 50eed167 (load 7 to 21): rust tests 662 of 663, a_join_among_seven_idle_players_misses_no_tick aborting, which passed alone (16 s); the steps after it run by hand all pass (doc tests 2 s, client linux 7, unit linux 0, ui analyze 0, ui linux 1, client asan 7, unit asan 0, ui asan 2); the suite but its drawn steps about 90 s (glue 10, prune 1, rust tests 60, the rest 19), CI's budget 105
- 2026-12-10 Criterion 4 restated to the lead's ruling on the A/B (accepted: within the benchmark's layout swing); review of 50eed167 fixed (a full frame's newcomer, levels past MAX_LIGHT, a job's tenancy, MAX_BODY_VOXELS derived, the allocator in lib.rs); the light job's cost measured on deb15
- 2026-12-10 Suite at 76fde0b9 (load 14 to 21): rust tests 664 of 665, a_join_among_seven_idle_players_misses_no_tick aborting, which passed alone (11 s); the steps after it run by hand all pass (doc tests 3 s, client linux 9, unit linux 0, ui analyze 0, ui linux 2, client asan 9, unit asan 0, ui asan 5); the suite but its drawn steps about 80 s (glue 4, prune 1, rust tests 47, the rest 28), CI's budget 105
- 2026-12-10 phase execute → finalize
