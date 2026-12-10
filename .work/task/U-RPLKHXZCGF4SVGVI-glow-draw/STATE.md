---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the C API feeds each actors frame to the light slots (bodies from the habitus, eyes, item lights only through ItemsContent::wielded_light) and exposes mork_core_light_slots, mork_core_light_slots_taken, MorkLightSlots and each actor row's actor light, read back by a C API test with their bounds
  - the client mirrors the slots to the GPU through a staging buffer, copying changed slots only, and its terrain and actor shaders combine carried lights with the sky and block light channel by channel; the CPU never-darker test over fine and coarse faces and actors' bodies passes; by day a glowstick adds light only where brighter than the sky; actors in a cave are as dark as the cave
  - no heap across steady pumps while carriers move, nor across a load, a release and the workers' completions
  - shots by night with and without the glowstick, an actor in the cave among them, linked through dert; PLAN §3's perf line measured on the reference machine; CI green on both jobs
---

# task/glow-draw

## Purpose
Night task 3's second half (slice/night PLAN §3, split from task/glow U-5DWCWPASYBQVMSTS at its step 2): the light slots the core fills reach the client, which draws terrain and actors lit by carried lights.

## Scope
In: the C API over the core half's slots (each actors frame fed to them, bodies from the habitus, eyes, item lights through `ItemsContent::wielded_light` frozen into the content block; `mork_core_light_slots`, `_taken`, `MorkLightSlots`, each actor row's light; the light-job timing); the client's GPU mirror of the slots and the terrain and actor shaders; the CPU never-darker test; the no-heap test with carriers moving, a load, a release and completions; night shots; PLAN §3's perf line on the reference machine.
Out: the GPU never-darker check (task 5); cone lights (tasks 4 and 6); the night frame run (task 7); carried light on the server.

## Context & constraints
- The core half is on main (716e4523): `world::light` (the flood, `ActorBox`, the grid and its pooled copies), `replica/lights.rs` (the slots, their jobs, publication).
- An item's light is looked up only through `ItemsContent::wielded_light`: the client's content block holds `WieldedLights`, that function's answer for every byte, so no number off the wire indexes past the items.
- The actor record has no spare byte (L-LV4XWVD3MPHJB3NI): nothing is added to the wire.
- A vector varying in terrain's fragment stage cost about 0.5 ms on the reference machine (L-Q3SNOLQFDSZW5XB5): the shaders add none.
- Static allocation (D-PSG42SGCEEZ762OS): the GPU mirror and its staging are sized at renderer init.
- The owner's calls on drive-calls/2026-12-10-glow, built on their first options until answered: box-size 37 kept; slot memory 1.77 MB accepted; the own light follows the server's positions (fed from the actors frame like every other actor's); a slotless actor is drawn by full sky light and no block light (`MorkActorLight::slotless`).


## Next
Proposed split, for the lead: this unit stops at criterion 1, done. Criteria 2 to 4 are a second pass of their own: a core change (a coarse face's level in quad word 1's free bits 24 to 31, so the shader can light a coarse face from the cell its level spans), the GPU mirror and both shaders, the CPU never-darker test, the no-heap test, shots, and the reference machine's runs interleaved with main. They would go to a new unit, say task/glow-shade, from this branch once merged; criterion 1 here is whole and drawn by nothing yet, so merging it changes no picture. Until then, step 2 starts from `client/src/terrain.c` (storage buffers at bindings 0 to 2, `v_seen` camera-relative; the world voxel is `v_seen` plus `eye_offset` over `eye_chunk`, so no varying is added) and `client/src/actors_render.c` (`lit()` draws at the sky's level; each row's `MorkActorsView::lights` replaces that).
The owner's four calls apply when answered: a second option of own-light-lag (the own light from the predicted position) changes `CoreApi::light_actor`, of slotless-default `MorkActorLight::slotless`; box-size and slot-memory change the core half's constants, not this unit's code.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- From task/glow (merged 716e4523): a light job costs about 0.8 ms of worker CPU with a carried light and 0.5 ms without (deb15 under load, release; the light_job_cost test), and a slot is relit whenever its carrier crosses a voxel; this unit's perf line measures it on rob1 with carriers walking as the held volume streams, against the workers' share of the frame.

- Step 1, the C API: `capi/src/lights.rs` (`MorkLightSlots`, `MORK_LIGHT_SLOTS`, the grid's and pooled copies' layout as header constants, each held to the core's by a const assert); `mork_core_light_slots` and `mork_core_light_slots_taken` (ffi.rs); `CoreApi::light_actor` feeds each actor of a frame to the slots (`LitActor::of`: body and eye from the kind's habitus where the server says it stands, the light from `WieldedLights`, an actor of a kind unknown or at the world's edge told of as unlit); `MorkActorsView::lights` per row, set before each actors' pump from the slots (`Remotes::light`); the timing `light-job` (code 19) from the workers' lighting histogram. Tests: c_api `the_light_slots_are_read_and_taken_through_the_c_api_within_their_bounds` (null core, no session, a session with no actors: empty slots, a change not made refused, a session ending); night `every_client_sees_the_glowstick_wielded` in full (the watcher's two live slots, each a player's, at the glowstick's level and colour, full at the grid's centre and nowhere brighter, the carrier's grid centred on its eye voxel, `changed` and its acknowledgement, both figures' rows lit within the levels); replica `an_actor_is_lit_over_the_voxels_its_habitus_spans`; items: the frozen table agrees with `wielded_light` for every byte; timings and the harness's name list updated. 72 targeted tests pass.

- The suite at 9e202420 on deb15, load average 14 to 18 from other worktrees: `mise run test` twice, 671 Rust tests each; the first failed `eight_walking_players_hold_the_tick_budget_and_the_steady_rate` and `a_join_among_seven_idle_players_misses_no_tick` (SIGABRT, the sim waiting on loads), the second only the latter; both pass rerun alone (25.8 s). The suite stops at its first failing step, so the steps after the Rust tests ran by hand: doc tests, client, unit, ui analyze, ui, the three windows and the three asan steps all pass. The suite but its drawn steps took about 70 s (Rust tests 44.5 s, glue 5, prune 1, doc 1, client 8, ui 1, asan 9), under that load; the drawn steps 55 s.

## Harvest
- [ ] decision: an actor of a kind the client's content lacks, or whose body or eye leaves the world, is told to the slots as unlit (`light_actor(None)`), so a slot it held is withdrawn and the frame's count still closes
- [ ] learning: an associated `const` on a `#[repr(C)]` struct is exported by cbindgen as `#define Struct_NAME`, without the MORK_ prefix, which the header check refuses; a `const fn` is not exported
- [ ] backlog: the split proposed in Next, criteria 2 to 4 as their own unit
- [ ] perf: step 1 adds no GPU work and, per actor of a frame, a `WieldedLights` lookup and three voxel moves on the API thread; the light jobs themselves are the core half's (about 0.8 ms of worker CPU each on deb15), now read as the `light-job` timing for the reference machine's line, not yet measured there
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 Step 1: the C API over the light slots, the actors frame fed to them, actor rows' lights, the light-job timing
- 2026-12-10 Stopped at step 1; the suite run; a split proposed for criteria 2 to 4
