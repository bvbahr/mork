---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - 'Frame: on the reference machine the crowd bench draws D256 (254 zombie_1, a crowd doll of the player''s kind and the bench''s own doll, 256 drawn, its counts checked as drawn) within the actors'' 4 ms GPU share and every frame limit (GPU p99 at most 14 ms, main-thread CPU p99 at most 8 ms, no system over 3 ms in any frame, actors-pump and actors-script included), by day and at night with a glowstick and a flashlight carried in view'
  - 'Pump: the actors-pump spikes at 256 are explained or bounded, with the evidence in this slice'
  - 'Comparison: the single-kind bogling bench (the actors trial) keeps its scenario, population, camera and timing and is measured beside the mix, its pre-LOD and post-LOD geometry baselines recorded apart (D-SMS3YQGY5HXLLELU), and any move of D-NDLPFZEBKPAENHEZ''s 128 reference is put to the owner, not made'
  - 'Announced capacity: the client sizes its drawn-actor table from the actor capacity the server announces, not its local content, with the table''s footprint stated at freeze and a test where the local and announced capacities differ; a base-set client joining a demo-horde server draws all 48 zombies'
  - 'Moved gate: if slice 1 (told) moved its D128 server-told frame gate here, that frame is rerun on the merged code once both slices have landed and its result is recorded, or the gate is recorded as moved on to slice 8'
---

# slice/crowd-draw

## Purpose
Milestone horde's slice 2, in the depth slot, for criterion 1 on the bench: 256 actors of the zombie-only workload drawn and posed on the reference machine within the actors' 4 ms GPU share and the 3 ms per-system limit, by day and at night. Today only one kind's GPU share has held 256, the mix is unmeasured, the framed crowd at 300 spawns overran the share, and the actors pump spikes at 192 and 256.

## Scope
In:
- the crowd's content gains a count per kind, so the bench draws the milestone's D128 and D256 workloads;
- the bench by day and at night with a glowstick and a flashlight carried in view (call 3);
- mesh LOD by distance, derived deterministically from the pinned meshes;
- composer LOD (far actors posed every k frames, staggered by id) and cuts to the pump's cycles per actor;
- the actors-pump spikes at 192 and 256, explained or bounded;
- cheaper vertices, only if the frame still fails after LOD;
- the rerun of slice 1's D128 server-told frame, if that gate moved here;
- the drawn-actor table sized from the server's announced capacity (owner, drive-calls/2026-12-16-after-told-tracer, crowd-draw-capacity = yes): the tracer showed a base client told all 48 zombies but drawing 15.

Out:
- per-actor culling, unless the frame scenario or play shows actors off screen costing the share (a crowd framed whole gains nothing from it);
- authored LOD meshes from skelly-assets (the owner is asked before any such request);
- the server-told D256 frame: slice 8;
- moving D-NDLPFZEBKPAENHEZ's working reference, or any budget: the owner's;
- rungs other than D128 and D256, unless one answers a named blocker.

## Context & constraints
- **Design:** the milestone's DESIGN.md (What exists, Crowd measurement; Risks) and PLAN.md slice 2. Each step's own design (the LOD derivation, the composer's stagger) goes in this slice's DESIGN.md before its code.
- **Already true:**
  - The client draws one instanced draw per occupied (kind, level) with rigid bones from a palette texture (D-BRIC4XEFD4VCJ7SO, `client/src/actors_render.c#actors_render_draw`); each actor's level is the mesh its distance picks (D-R37EWRSJYI4E3JIJ, `Table::pump`).
  - The bench's crowd is the core's scripted crowd (`capi/src/crowd.rs#Crowd`, D-SMS3YQGY5HXLLELU), stood by `mork_core_crowd_stand` with one count and a single kind (or `MORK_ACTOR_KIND_MIXED` for a uniform mix), or by `mork_core_crowd_stand_counts` with a count per kind; it scripts no carried light.
  - The `actors` trial draws one kind (bogling, `content/sets/trial.ts`); its GPU share held at 256 (3.95 of 4 ms), and 128 is the working reference because 192 and 256 broke once on actors-pump (D-NDLPFZEBKPAENHEZ). The single worst frame counts (D-JVNQJB5E4K65TZ52).
  - The pump costs about 7,000 cycles an actor (B-YQYKVBXID4UQALRM); the walk over capacity costs microseconds, not the milliseconds (L-3BRX7IV4VTFUCQIC); after idle the isolated pump breached 3 ms on extra cycles per instruction (L-4PD3W3AQA7PIVYPG).
  - In any mix the player doll's 14,914 triangles dominate (bogling 2,060, gorehorn 2,814).
- **Must stay true:**
  - the composer held to skelly-assets' fixtures within 1e-11 for every actor posed (D-BRIC4XEFD4VCJ7SO);
  - per-build determinism of the derived LOD meshes and the stagger (D-276Z5EFVMZJ73CIW);
  - static allocation: LOD meshes and pose caches sized from declared capacities, their footprints stated at freeze (D-PSG42SGCEEZ762OS);
  - the counts and the LOD distances in content, the mechanisms in the engine (D-3POLEMZNRYHNLS6C);
  - the bogling bench's scenario, population, camera and timing unchanged, its geometry baselines pre-LOD and post-LOD kept apart (D-SMS3YQGY5HXLLELU).
- **Owner calls** (sheet `drive-calls/2026-12-15-horde-and-backlog.ask.json`, answered 2026-12-15): calls 1 (256 in view) and 3 (a glowstick and a flashlight at night) are the defaults; call 2 is zombie-only, so D128 is 126 zombie_1 and D256 254, each with a crowd doll of the player's kind and the bench's own doll. How LOD meshes are derived is delegated; the owner judges their look in play.
- **Budgets** (D-CBCY4M2MH23FPM7A, the reference machine, powersave): GPU p99 14 ms with actors 4 ms; main-thread p99 8 ms; no system over 3 ms in any frame.
- **Runs, named up front** (one serial queue on the reference machine, shared with slice/told): `mise run deploy U-OU57ZJ47QSKW2V25 <run>` for `crowd-d128`, `crowd-d128-night`, `crowd-d256` and `crowd-d256-night` after each step (plain `crowd` is the bogling bench); `trial-actors` for the comparable bogling bench; `world` for the isolated pump bench (`actors_pump::bench`) when the spikes are investigated.
- **Absorbed backlog:**
  - B-H4A3HQP4RZLBSDJG (Origin, below): its candidates, biggest first.
  - B-YQYKVBXID4UQALRM: cut the composer's cycles per actor; profile posing in `core/src/actors/` and palette assembly, measured against the `actors` trial and the spikes. Every cut raises the actors' limit in proportion: about 330 actors by p50 and 256 by worst frame at the floor clock.
  - B-Y2USTBOURUFGQ3NX: above the floor-clock median the pump spikes up to 1.55 times; at 192 and 256 the crowd broke once in five runs (3.38 and 3.20 ms). Measured spikes showed no preemption, page fault or CPU change, and actors-script slowed with them; the isolated pump at 256 went over 3 ms 3 and 5 times in 20,000. Open causes: interrupts charged to the thread, a busy hyperthread sibling, cache effects, shared actor data, clock transitions. Logs in the build host's scratch under U-PAZSVJZ3RHP6ZTM2's `logs`; evidence in slice/limits' closed STATE.

### Origin
Promoted from backlog: B-H4A3HQP4RZLBSDJG Crowd draw cost: distance LOD and cheaper vertices

### Why
The framed single-kind crowd at 300 spawns (301 drawn) on the reference Radeon VERDE exceeded 4 ms by 0.571 ms: actors 4.374 plus upload 0.197 ms, both p99 upper bounds (U-25AUAKLX5ZM3LGZ3, 7594480851). This exploratory horde load is not a miss at the working 128 (D-NDLPFZEBKPAENHEZ).

Historical comparison only, different renderer provenance and geometry: on the reference machine the crowd of 300 humanoids takes 5.6 ms of GPU time, triangle-bound: 733k triangles for about 50k fragments. Beside terrain's 7 ms share that is over 12 ms, too much for a 60 Hz budget on the reference, and 1.6 ms over the actors' 4 ms (D-CBCY4M2MH23FPM7A).

### Notes
perf. Candidates, biggest first: distance LOD (2–4x fewer triangles), per-actor frustum culling, packed 12–16 byte vertices, yaw baked into bone matrices, two texels per bone. Measure each on the reference machine (D-BRIC4XEFD4VCJ7SO).
- Overarching review 4 (F8), 2026-12-08: the crowd baseline has moved. The crowd (then client/src/crowd.c, now the core's `capi/src/crowd.rs`, D-SMS3YQGY5HXLLELU) picks kinds uniformly, so a third of the 300 is now the player doll at 14,914 triangles against the bogling's 2,060 and the gorehorn's 2,814: about 1.98M triangles, some 2.7 times the 733k of the 5.6 ms baseline. task/doll-mesh's run on the reference machine read gpu-actors p50 about 23 ms; it is a new stress baseline, not a regression against the old one (since re-measured mobs-only on trial-actors, D-NDLPFZEBKPAENHEZ).


## Next
Step 4 (the pump's spikes). The owner judged 2b's look in motion at both thresholds (20 and
35 m) "looks fine" on the demo (sheet 2026-12-16-lead-trial, lod-look), so no hysteresis is needed; the owner still judges 3b's held poses beyond 35 m; D256 holds every limit as it stands, so the later steps are for the pump's spikes,
the announced capacity and the near field. The doll's second level keeps 0.2535 of its triangles against 0.25 asked:
the parts kept whole by the fallback add to it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 1a: the crowd's content states a count per kind (client.json world.actor_counts, adding up to world.actors); capi/src/crowd.rs stands it by exact selection sampling, in placement and draws the same for the same counts, allocating nothing. Crowd module tests: each kind's standing count matches its content, the four workload sets (126+1 and 254+1 zombie_1 and doll by day, the zombies alone by night) stand as the milestone counts, standing and scripting a counted crowd allocate nothing; the bogling bench's draw tests (the_draw_is_the_one_the_client_made and the single-kind and uniform-mix forms) pass unchanged. Per-kind drawn counts are reported by the client as 'actors: kind <k> drawn <n>'.
- 1b: the zombie-only workloads (126 and 254 zombie_1 plus two dolls, drawn 128 and 256, per-kind drawn counts as the content states; by night the seat's glowstick and the client's flashlight in view, 'crowd' viewpoint shot kept), reference machine, build 9adb2f33ab, p99 ms: D128 day gpu 6.39 (actors 2.48, frame cpu 2.85, actors-pump 1.29, max 1.38); D128 night gpu 8.10 (actors 2.46, cpu 2.88, pump 1.38, max 1.61); D256 day gpu 8.96 (actors 4.53, cpu 4.22, pump 2.50, max 2.92); D256 night gpu 10.59 (actors 4.54, cpu 4.22, pump 2.53, max 2.55). The actors GPU share is gpu-actors plus gpu-upload p99 (tools/harness/src/trial/logs.rs): D128 day 2.606 and night 2.585 ms; D256 day 4.708 and night 4.722 ms. D128 holds every limit; D256 is about 0.72 ms over the 4 ms share by day and by night, its total gpu and main CPU within budget. trial-actors (bogling bench, unchanged) beside them: 64 and 128 held in their one run each, 256 in all three of its runs (3.9 ms of the share); 384 broke in all three of its runs and 512 in its one, on the share and system.max.

- 2a: the derivation is `core/src/actors/lod.rs#derive`, run by `Rigs::load` for every kind (a mob's GLB, a doll once assembled) in the measure pass and the fill pass alike; the levels are `Kind::lods`, and `world.actor_lod` (`from_m`, `keeps`) in client content is validated by `ClientWorldContent::validate_actor_lod` (distances grow, shares fall, each above 0 and below 1, at most three levels), read by `ContentFiles::read` and handed to `Rigs::load` by `ContentFiles::place`. Tests: lod.rs's module tests (the best grid taken where the survivor counts are not monotonic and not the first grid past the target; a one-triangle part and a quad kept whole by the fallback; a part every grid empties; zero-area source triangles with no plane and every cell's quadric finite at every grid; equal errors going to the least source vertex, not the first met; a part with no extent; a face across bones keeping its kind whole; differently coloured corners on one representative, each corner its own colour and none shared across colours; collinear representatives discarded and the larger of a repeated triangle kept; a nonfinite position or normal refused as `LoadError::Broken`; a mesh derived twice with identical values); `core/tests/actor_lod.rs` (the four base kinds: filled equals measured, derived twice with identical vertex and index values, every level triangle on one bone and no level larger than the one before); `core/tests/actor_table.rs` (a load with levels leaves the heap as it found it); `capi/tests/c_api.rs` (on the base content the measured block loads and one alignment unit less does not, with the levels of `client.json`, each level adding bytes, levels that do not fall are refused as bad content); `content/client.rs` (the validation's refusals). Footprint at freeze, base content, 2 levels (0.5, 0.25): block 2,989,120 bytes without levels, 4,211,776 with one (0.5), 4,863,744 with both, 1,874,624 more (+62.7 %), 7.25 % of the 64 MiB `content_block_budget_kib`; the c_api test prints these and checks that a block of the measured size loads and one alignment unit (64 bytes) less does not, so the fill is exactly the measure. The four kinds' part of it: 2,980,672 and 4,855,360 (1,874,688 more), from `core/tests/actor_lod.rs`; the record 8,448. Triangles by level: bogling 2,060 / 733 / 383; gorehorn 2,814 / 1,072 / 564; shambler 2,414 / 987 / 420; player 14,914 / 7,297 / 3,780. The doll's second level keeps 0.2535 of its triangles against 0.25: the parts kept whole by the fallback add to it. Not measured here: geometric error and the look, which the owner judges in play at 2b.

- 2a cost: main's CI went red at 2a (the suite but its drawn steps, 112 s of 105 s; the five runs before took 83 to 96 s). The derivation ran 84 times in one suite (42 loads, each a measure and a fill pass) at about 270 ms a pass in the test profile with two levels, 528 ms with four, 139 ms with one: about 22 CPU-seconds, over the rust tests. It was laying all 64 grids over each part once per level, though a grid's survivors do not depend on the share asked for. `derive` now evaluates the 64 grids once for all the levels, then rebuilds one candidate for each level that has a best grid, `survivors` sorts instead of mapping, and a derive of no levels (`&[]`, which most suite callers pass) returns at once, before any grid search: 147 ms a pass with two levels and 156 ms with four, the same as with one. Output unchanged: the four kinds' levels hashed over their vertex and index bits are identical before and after for the base levels, for four levels and for one, and the block sizes are equal; the lod tests pass as they were. On CI the same code swings by a quarter between runs, so the saving is not seen there: "the suite but its drawn steps" took 85 and 86 s before 2a (two runs), 88, 96 and 112 s at 2a's own commit (three), and 113, 102 and 103 s with this change (three), against its 105 s. Those CI runs were before the no-levels return. Locally the rust tests' user CPU was 3m21 at 2a and with the first form of the change, and 2m59 and 3m14 with the no-levels return (nextest, 16 cores, loaded); the derivation is about 15 CPU-seconds of it (74 passes of about 210 ms), so it is a small part of what swings.

- 2b: the level is picked by `Rigs::level_at` in `Table::pump`; the draw test is `core/tests/actor_table.rs`'s `an_actor_is_drawn_by_the_level_its_distance_gives_and_each_pair_is_one_range` (an actor of each kind at 0, 19.99, 20, 34.99, 35 and 300 m along Z, 20 m along X, 35 m along Y, and diagonally at 19.9, 20.01, 19.9 and 34.6 m: each level starting at its distance exactly whichever way the actor lies, rows ordered by kind and then level, each (kind, level) pair one range holding its actors, a second pump moving the farthest actors to the camera and emptying the farthest level's ranges, each level's mesh coarser than the last and none past the last), with `capi/tests/c_api.rs` for the mesh call's level and `mork_core_actor_levels`. Reference machine, build 4f36c3db7f, one run each, p99 upper bounds, against step 1b's figures. Each run reports `actors: <n> drawn, <v> vertices, <t> triangles, <d> draws, <b> bones` and `actors: level <l> drawn <n>`:

  | run | actors | vertices | triangles | draws | gpu-actors | gpu-upload | share | gpu | frame cpu | pump p99 (max) |
  |---|---|---|---|---|---|---|---|---|---|---|
  | crowd-d128 | 128 | 161,948 | 60,480 | 2 | 0.638 | 0.123 | 0.761 | 4.52 | 2.59 | 1.22 (1.49) |
  | crowd-d128-night | 128 | 161,948 | 60,480 | 2 | 0.631 | 0.124 | 0.755 | 6.20 | 2.88 | 1.38 (1.78) |
  | crowd-d256 | 256 | 306,588 | 114,240 | 2 | 1.103 | 0.181 | 1.284 | 5.54 | 4.00 | 2.43 (2.61) |
  | crowd-d256-night | 256 | 306,588 | 114,240 | 2 | 1.119 | 0.179 | 1.298 | 7.10 | 4.22 | 2.56 (2.65) |

  Before (1b): share 2.606 and 2.585 (D128), 4.708 and 4.722 (D256), triangles drawn 334k and 643k, gpu 6.39, 8.10, 8.96 and 10.59, frame cpu 2.85, 2.88, 4.22 and 4.22. In the last upload of each of the four runs every actor is drawn at level 2 (`level 2 drawn` equals the actors drawn, both kinds, the bench's own doll included): the counts are those of the final upload, not of the whole measured window, and the bench's crowd is placed 38 m and farther from the eye, past the 35 m start of level 2, so two draws are occupied; whether an actor that walks was nearer at another frame of the window is not verified. The share limit (4 ms), gpu p99 (14 ms) and main-thread p99 (8 ms) hold at D128 and D256, by day and by night. The worst system of each run by its largest single frame (thread cpu, every `timing` line but the frame's own and the GPU's) is `actors-pump` in all four: 1.49 ms (D128), 1.78 ms (D128 night), 2.61 ms (D256) and 2.65 ms (D256 night), so the 3 ms per-system limit holds with 0.35 ms to spare at the worst; the next system is the terrain upload at 0.60 to 0.71 ms. The pump's spikes remain (step 4's).

  Against the hypothesis (about 1.5 to 1.6 ms of share at D256 on about 172k triangles, about 1.0 ms at D128): the triangles drawn are 114k, not 172k, because level 2 of the shambler keeps 420 of 2,414 triangles (0.174) where the estimate took 0.25, and the bench's own doll is at level 2 too, not whole; the share is 1.28 to 1.30 ms at D256 and 0.76 ms at D128, below both estimates. The 1b linear fit (about 0.33 ms plus 6.8 us a thousand triangles) predicts 0.74 ms at D128 (observed 0.76) and 1.11 ms at D256 (observed 1.28 to 1.30): geometry dominates, and the 0.17 to 0.19 ms over at D256 is more than the fit's, which the doubled rows may explain (gpu-upload is 0.18 against 0.12 ms at D128); no run separates the two.

  `trial-actors`, with its scenario, population, camera and timing unchanged and its geometry now level 2 (the post-LOD baseline; the figures before 2b are the pre-LOD one), beside them (build 31ce36d10d, the corrected branch, reference machine): the bogling bench's GPU share holds at 768 actors (3.05 to 3.82 ms, noisy) and breaks at 1024 (4.02 to 4.97), where before 2b it held 3.95 of 4 ms at 256; the frame limit holds at 192 and breaks at 256 on `system.max` in one of three runs (2.54 to 3.16 ms there, 1.88 to 2.05 at 192), the same limiter as before. At 256: share 1.1 ms, gpu p99 5.3 ms, main cpu p99 3.4 to 4.1 ms; at 128: share 0.7, gpu 4.9, cpu 2.8. Every rung's final upload is entirely level 2 (`level 2 drawn` equals the actors drawn, 65 to 1025, two draws, 101,828 triangles at 256), so the bench stands every bogling past 35 m, as far as a final upload shows. The reference is unchanged here: whether D-NDLPFZEBKPAENHEZ's 128 moves is the owner's, kept as a Harvest decision.

  Checks: `mise run check`, `mise run analysis` and `timeout 10m mise run test` pass (the suite took 100 s of its 151 s budget, unmeasured).

- 3a: the profile (stage timers over a 256 crowd of zombies and a doll in sixteen, thrown away after) put a walking mob's cost, per pump, at the walk's sampling (about 77 us), the ground fit (54), the final forward kinematics (38), the blend (34), the idle (64), the attack and flinch overlays (22), the head yaw (10) and the palette conversion (18). The idle was composed for every walking mob and read by none whose speed reached the walk's idle blend speed (`Humanoid::compose_pose` now composes it only where the blend takes it). One cut, by that profile; the poses are not changed: a palette and placement hash (FNV over every f32 bit of 2,400 pumps of 256 actors, attacks, flinches, builds, jumps) is the same before and after at crowd speeds (0.2 to 1.6 m/s) and at up to 3.2 m/s, and the composer's fixtures, `actor_conformance`, `doll_gaits` and `actor_table` pass in the suite; `actor_table`'s new test holds a mob at its idle blend speed, and just above it after scratch primed with slower walks of both stances, to an independently sampled and ground-fitted walk whatever its stance, and a slower one to two. The 11.8 % below is cycles from `actors_pump::counted` over the trial-actors bogling bench (pump only, 256 actors back to back); the `crowd-d256` figures after it are the zombie workload's actors-pump thread CPU timings in ms, a different crowd and measure, so the two are not one number. Reference machine, one run each, deploys of the commit before (f1ddf0f021) and of this (bbcdd06101); `actors_pump::counted`'s 256 actors back to back (the trial-actors bogling crowd), whose cycles are a pump's all counted over its span:

  | | before | after |
  |---|---|---|
  | cycles p50 a pump | 1,754,283 | 1,547,558 |
  | cycles an actor | 6,853 | 6,045 (-11.8 %) |
  | instructions a pump | 3,978,015 | 3,599,703 |
  | cpu p50 / p99 / max, us | 489 / 534 / 858 | 432 / 463 / 779 |
  | 128 actors, cycles an actor | 6,852 | 6,067 |

  `crowd-d256` (the zombie workload, 256 drawn, by day, one run each), actors-pump thread cpu, ms: p50 1.23 to 1.02, p95 1.94 to 1.36, p99 2.43 to 2.00 (upper bound 2.46 to 2.02), max 2.53 to 2.81; frame cpu p99 4.07 to 3.65; gpu p99 unchanged (5.50). The max is one frame of 3,325 and rose, as the spikes step 4 takes (no cause was sought here): it stays under the 3 ms system limit by 0.19 ms, where it had 0.47. The after-idle bench pace (the clock the budget is judged at) at 256: p50 2,272 to 1,999 us, p99 2,344 to 2,069, 4 over 3 ms before and 2 after.

  Tried and dropped, each measured alone against the same hash and not better than the run's noise: reading only the extents' bones' chains for the ground fit (ground fit 54 to 43 us but the final forward kinematics 38 to 58, net nothing); `x.fract()` for the two `% 1.0` wraps of a clip's cursor (sample 77 to 79 us). Left: a slerp's acos and its first sin depend only on the two frames and the bone (about 22 % of the clips' slerps take the trig path, 4 libm calls each, most of the sampling), so storing them per frame pair at load would halve the sampling's trig, about 7 % of a pump, at the price of a table in the block and the loaders.
- 3a merged 2c2c7dd7 (review merge-ready after two lows fixed), main CI 49855396228; merged gate suite 99 s of 151; bundle 67.2 MB packed

- 3b: far actors are posed once in `every` pumps (DESIGN.md, Posing far actors less often). Content `world.actor_pose` is `{ far_from_m: 35, every: 2 }` in `content/local/client.ts`, validated by `ClientWorldContent::validate_actor_pose` (distance at least 1 m, `every` 1 to 16), handed to the rigs by `ContentFiles::place` (`Rigs::with_far_pose`; the rigs pose every pump until given one, so every test that names no rate is unchanged). `Table::pump` poses a far actor (`Rigs::is_far`, the 3D distance the level pick uses) in the pumps of its phase and otherwise copies its last pose from `Table::poses`, a palette row a slot sized at freeze (2,400 bytes a slot at 50 bones: 650,400 bytes for the 271 slots of a D256 day client, 255 crowd and 16 player, 270 at night; the 64-slot table of the tests 187,456 to 341,056 bytes), allocating nothing. A phase is taken on entering the far population, the first of the least held (`Table::phase_counts`, kept as actors leave, those that leave in a pump before any arrives), so the share a pump poses is even whichever slots the crowd stands in, though selective departures leave it uneven until replacements arrive, the persistent actors keeping their phases; the pump's own schedule is a counter modulo `every` apart from the public pump count, which wraps. Review round 1 fixes: a first-person mob's held pose is cleared before its row is skipped; a first version's `(pump + slot) % every` posed every actor of slots 0, 2, 4 on the same pump at `every` 2; the counters overflow; the row's floats past its kind's bones are zeroed so rows compare by actor. Why 35 m and 2: 35 m is where the coarsest mesh starts, so a held pose is drawn where the actor is smallest, and the crowd bench (38 m and farther) and the bogling bench both stand past it, so the measured runs are of the staggered pump; a pose at most one pump old is the least a stagger can ask. `every: 1` is the unstaggered client, which is how a run compares with the step before. Tests, all in `core/tests/actor_table.rs` and `content/client.rs`, held to an every-pump table by an oracle (`Stagger`) that reads each actor's phase and compares palettes by handle: 48 far actors of every loaded kind (the kinds outnumber `every` 3, so no kind sits in one phase), the first pump poses all 48, each later pump 16, the phases 16 each, no actor drawn other than as posed at its last turn and none held `every` pumps, that pose bit-identical to the one an every-pump table makes at that pump (so the fixtures' within the f32 palette, `palette_is_the_composer_in_f32`, holds at every posed frame), held poses differing from the pump's own (the crowd moves), a second table of the same crowd with the same poses and counts every pump, and a pump with held poses allocates nothing; 16 far actors in every other slot, `every` 2: phases 8 and 8, then the phase-0 actors leave and 8 new ones fill it, 8 a pump throughout; a new actor, one that comes near and one that goes far again out of their turns are posed at once, and a held one keeps its pose until its turn; a far mob seen from its own eyes for several turns and let go off its turn is posed at once, not drawn as before; a held actor crossing an LOD boundary off its turn keeps its pose, and a freed slot stood as another kind is posed at once; rates 2, 3, 5, 7 and 16 over ten times their length keep each far actor once in any `every` pumps. Crossing `u64::MAX` is not run: the table has no counter setter and the schedule no longer reads the counter; the content's validation (accepts 1 and 16, refuses 0, 17 and a distance of 0). Gate on the commit: `mise run check`, `mise run analysis` and `timeout 10m mise run test` pass, the suite 102 s of its 151 s budget (unmeasured, the build host).

  `crowd-d256` (the zombie workload, 256 drawn, by day, reference machine, one run each, ms), 3a's run (build bbcdd06101) against this change's (build 3b6f29f7e2, `every` 2 beyond 35 m, the whole crowd past it: the crowd stands 38 m and farther):

  The 3b column is the first version (stagger by slot, build 3b6f29f7e2); "3b, phases" is review round 1's (a phase per actor, build a68d267a3f), one run each, the same bench:

  | | 3a | 3b | 3b, phases |
  |---|---|---|---|
  | actors-pump p50 | 1.02 | 0.77 | 0.81 |
  | actors-pump p95 | 1.36 | 1.10 | 1.19 |
  | actors-pump p99 (upper bound) | 2.00 (2.02) | 1.17 (1.18) | 1.25 (1.26) |
  | actors-pump max | 2.81 | 1.63 | 1.71 |
  | frame cpu p99 (upper bound) | 3.65 | 2.85 (2.88) | 2.91 (2.94) |
  | frame cpu max | not recorded | 3.33 | 3.29 |
  | gpu p99 | 5.50 | 5.50 (upper 5.56) | 5.50 (upper 5.56) |
  | gpu-actors + gpu-upload p99 | 1.284 (2b's run) | 1.28 (1.10 and 0.18) | 1.28 (1.10 and 0.18) |
  | worst system by its largest frame | actors-pump 2.81 | actors-pump 1.63, then terrain-upload 0.71 | actors-pump 1.71 |

  The phases cost about 0.04 ms at p50 over the slot stagger (the per-row tail zeroing and the phase test), and the crowd's share a pump is now even (8 of 16 each at `every` 2 in any slot layout) where the slot rule posed the crowd in consecutive slots evenly only. Still no system over 3 ms in any frame (frame cpu max 3.29 ms in one frame of 3,323).

  Frames over 3 ms: the log reports percentiles, not a count. No system went over 3 ms in any frame (the worst, actors-pump, peaked at 1.63 ms: 1.37 ms under the limit where 3a had 0.19). The whole frame's main-thread cpu peaked at 3.33 ms in one frame of 3,330, and its p99 upper bound is 2.88 ms, so fewer than 1 % of frames (under 34) were over 3 ms, and the count itself is not known. The pump's p50 fell by a quarter and not by a half; not profiled here, but a far actor still advances its clocks, picks its level and copies its held pose each pump, and the pump's walk over the table's rows by kind and level is the same (step 4's to explain). The share, gpu p99 and the draws are unchanged, as the geometry is (`actors: 256 drawn, 114,240 triangles, 2 draws`). `trial-actors` was not run for this step: its bogling bench also stands past 35 m, so it is posed one pump in two now and its pump figures are a new baseline; a run with `every: 1` gives the pre-3b one.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: the suite budget's margin ("the suite but its drawn steps", 105 s) is under 20 s against CI swings of about 25 s between runs of the same code (2a's commit took 88, 96 and 112 s); two cheaper derivations remain open: a per-process cache of derived pieces, which drops the second of each measure and fill pair, and skipping coarse grids that cannot beat the best found
- [ ] backlog: the crowd bench stands every actor past 35 m, so levels 0 and 1 are drawn on it in no final upload, and the near field (a crowd within 20 m, which costs what it did) is unmeasured; a viewpoint or a second framing that puts a share of the crowd inside each threshold would measure the levels' mix
- [ ] decision: trial-actors' bogling bench (256 at the same distances) now draws at level 2 as well, so its figures no longer compare with the runs before 2b; whether D-NDLPFZEBKPAENHEZ's 128 reference moves is the owner's
- [ ] perf: the level pick adds one sqrt-free distance an actor to the pump (pump p99 at D256 2.43 and 2.56 ms against 2.50 and 2.53 before, not separated); not done: hysteresis (not asked), per-actor culling; gap: `Rigs::level_at`'s mixed-bone branch (a kind whose parts cannot be told apart is drawn whole) has no test at the table
- [ ] perf: 3a cut one thing the profile showed (the idle composed and unread by a mob walking at full weight, 6,853 to 6,045 cycles an actor); not done: the per-frame-pair slerp angles (about 7 % of a pump, a table in the block), a sparser ground fit (no net gain measured), the per-actor phase of an idle's oscillators (a sine per oscillator per pump, constant for an actor), the doll's gaits (the crowd has two); gap: the spike at 256 (max 2.81 ms in the crowd run, step 4's)
- [ ] decision: far actors are posed once in `every` pumps from `far_from_m`, a client-only cadence (client content `world.actor_pose`, provisional 35 m and 2; the server and the sim never see it). Each takes a phase on entering the far population, the least held, so the share a pump poses is even whichever slots the crowd stands in (while arrivals fill what departures empty: persistent actors keep their phases) and none is starved; a held pose is a palette row a slot, drawn as last posed while placement, level and light follow every pump; a new or newly far actor is posed at once. Why: the pump is the client's largest main-thread system at D256 and a far actor's pose is the smallest on screen, so the cost is paid where it shows least, and the content can undo it (`every: 1`). Refs `core/src/actors/table.rs#Table::pump`, `core/src/actors/rigs.rs#Rigs::is_far`, `core/src/content/client.rs#ActorPoseRate`
- [ ] decision: the owner judges the held poses in motion (a far mob's walk and a far doll's gait at half rate beyond 35 m), and may move `far_from_m` or `every`; a visible choppiness is fixed in content (a larger distance, or `every: 1`), not in code
- [ ] perf: a far actor still costs the level pick, the clocks' advance and a palette copy a pump; not done: skipping the clocks' advance for a far actor (it would change when a gait phase wraps), a nearer second rate (every 4 beyond 60 m), a cache narrower than a full palette row
- [x] decision: the lead adds `core/src/actors/lod.rs#derive` and `core/src/content/client.rs#ClientWorldContent` to D-R37EWRSJYI4E3JIJ's refs on main, at merge

## Log
- 2026-12-15 initialized
- 2026-12-15 absorbed B-YQYKVBXID4UQALRM and B-Y2USTBOURUFGQ3NX whole; their code was checked to exist; scope, constraints and PLAN.md from the milestone's PLAN.md slice 2
- 2026-12-15 phase initialize → execute
- 2026-12-15 1a: a count per kind in the crowd's content
- 2026-12-15 1b: night visit with carried lights; zombie-only workloads measured at D128 and D256, day and night (owner's call 2)
- 2026-12-16 2a design: LOD derivation settled in DESIGN.md (per-bone vertex clustering at load, levels in client content), D-R37EWRSJYI4E3JIJ recorded. A throwaway measurement (meshoptimizer's simplifiers over the pinned meshes, not kept) chose clustering over edge collapse
- 2026-12-16 2a design reviewed (adopt with changes), all eight findings applied:
  - a bounded candidate search with a fallback to the original part;
  - a valid-input and survivor contract, with its tests;
  - the GPU estimate made a hypothesis, with 2b's separate counts;
  - D-R37EWRSJYI4E3JIJ cut to why and refs;
  - the switch distances provisional, judged in motion;
  - the allocation path and an honest footprint;
  - the determinism rationale corrected;
  - the coarse-mesh claim dropped
- 2026-12-16 2a design re-reviewed (adopt with two changes), both applied:
  - degenerate source geometry is defined before the quadrics: zero-area triangles add no plane, and a zero-extent part is kept whole;
  - a mixed-colour corner test is added
- 2026-12-16 2a: the LOD derivation and `world.actor_lod` built and tested; the kind's `Lods::mixed_bone_faces` stands for the design's "the load notes it", the load having no log
- 2026-12-16 2a review fixes: ties go to the least source vertex; the block evidence is on base content and checks the exact fill; the quadrics are asserted finite; the decision's refs are left to the lead as a Harvest item
- 2026-12-16 2a cost: the derivation's time cut to about half by clustering each part once for all the levels (task/crowd-lod-cost)
- 2026-12-16 owner (drive-calls/2026-12-16-after-told-tracer, crowd-draw-capacity = yes): scope and a criterion gain the drawn-actor table sized from the announced capacity
- 2026-12-16 2b: the core picks each actor's level by distance (`Rigs::level_at`), orders rows by kind and level, and the renderer draws each occupied pair once; the mesh call takes a level
- 2026-12-16 2b review 1: the GPU buffer pool is sized from the renderers' declared bounds (64 kinds at 4 levels no longer overrun sokol's 128), a refused buffer fails the actors' init, the draw test covers distances along every axis and a move between levels, and the mesh call's doc no longer promises each level coarser
- 2026-12-16 2b review 1: trial-actors run beside the crowd runs on the corrected branch (build 31ce36d10d): share holds at 768 and breaks at 1024, every final upload entirely level 2; the evidence says last upload where it said never, and names each run's worst system (actors-pump)
- 2026-12-16 2b: the four crowd-d runs measured (build 4f36c3db7f); every actor draws at level 2, the share fell to 0.76 ms at D128 and 1.28 to 1.30 ms at D256, below the hypothesis; the look in motion is the owner's
- 2026-12-16 3a: a mob walking at full weight no longer composes its idle; 6,853 to 6,045 cycles an actor at 256 (bogling bench), actors-pump p99 2.43 to 2.00 ms in crowd-d256; poses bit-identical
- 2026-12-16 3b: far actors (35 m and past, content) are posed once in two pumps, staggered by slot, drawn as last posed between; near, new and newly far actors posed at once (task/crowd-draw-3b)
- 2026-12-16 3b review 1: the stagger is a phase each far actor keeps (least held on entering), not a function of the slot; a first-person mob clears its held pose; the schedule is a counter modulo `every`, the pump count wraps; the oracle tests cover every kind, sparse slots, LOD change and a restood slot; slot count corrected to 271
- 2026-12-16 3b review 2: the phases of the actors that leave the far population in a pump are freed before any is given (a second pass over the slots; regression test for slot 0 going far as slot 2 goes near); the every-kind test counts every (kind, phase) pair; the even-share claim qualified; 2b's look in motion recorded as the owner's "looks fine". No new measured run: the pump adds one scan of the slots for phase assignment; its incremental cost is unmeasured
