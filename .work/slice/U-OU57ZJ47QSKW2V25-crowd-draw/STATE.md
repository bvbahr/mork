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
  - 'Comparison: the single-kind bogling bench (the actors trial) is kept as it is and measured beside the mix, and any move of D-NDLPFZEBKPAENHEZ''s 128 reference is put to the owner, not made'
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
  - The client draws one instanced draw per kind with rigid bones from a palette texture (D-BRIC4XEFD4VCJ7SO, `client/src/actors_render.c#actors_render_draw`), with no LOD.
  - The bench's crowd is the core's scripted crowd (`capi/src/crowd.rs#Crowd`, D-SMS3YQGY5HXLLELU), stood with one count and one kind or a uniform mix of kinds; it scripts no carried light.
  - The `actors` trial draws one kind (bogling, `content/sets/trial.ts`); its GPU share held at 256 (3.95 of 4 ms), and 128 is the working reference because 192 and 256 broke once on actors-pump (D-NDLPFZEBKPAENHEZ). The single worst frame counts (D-JVNQJB5E4K65TZ52).
  - The pump costs about 7,000 cycles an actor (B-YQYKVBXID4UQALRM); the walk over capacity costs microseconds, not the milliseconds (L-3BRX7IV4VTFUCQIC); after idle the isolated pump breached 3 ms on extra cycles per instruction (L-4PD3W3AQA7PIVYPG).
  - In any mix the player doll's 14,914 triangles dominate (bogling 2,060, gorehorn 2,814).
- **Must stay true:**
  - the composer held to skelly-assets' fixtures within 1e-11 for every actor posed (D-BRIC4XEFD4VCJ7SO);
  - per-build determinism of the derived LOD meshes and the stagger (D-276Z5EFVMZJ73CIW);
  - static allocation: LOD meshes and pose caches sized from declared capacities, their footprints stated at freeze (D-PSG42SGCEEZ762OS);
  - the counts and the LOD distances in content, the mechanisms in the engine (D-3POLEMZNRYHNLS6C);
  - the comparable bogling bench unchanged (D-SMS3YQGY5HXLLELU's comparability).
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
Step 2b, as DESIGN.md's "Left to step 2b" lists it, from the levels 2a leaves in each `Kind::lods`:
- the core picks each actor's level by its distance, from `world.actor_lod`'s `from_m` (2a carries only the shares to
  `Rigs::load`; the distances are still in client content, unread);
- the rows are ordered by kind and then level, one instanced draw for each occupied pair;
- the mesh call gains a level.

It tests the design's geometry-dominated hypothesis of about 1.5 to 1.6 ms for D256, which is not a bound. The owner
judges the look in motion at both thresholds. The doll's second level keeps 0.2535 of its triangles against 0.25
asked: the parts kept whole by the fallback add to it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 1a: the crowd's content states a count per kind (client.json world.actor_counts, adding up to world.actors); capi/src/crowd.rs stands it by exact selection sampling, in placement and draws the same for the same counts, allocating nothing. Crowd module tests: each kind's standing count matches its content, the four workload sets (126+1 and 254+1 zombie_1 and doll by day, the zombies alone by night) stand as the milestone counts, standing and scripting a counted crowd allocate nothing; the bogling bench's draw tests (the_draw_is_the_one_the_client_made and the single-kind and uniform-mix forms) pass unchanged. Per-kind drawn counts are reported by the client as 'actors: kind <k> drawn <n>'.
- 1b: the zombie-only workloads (126 and 254 zombie_1 plus two dolls, drawn 128 and 256, per-kind drawn counts as the content states; by night the seat's glowstick and the client's flashlight in view, 'crowd' viewpoint shot kept), reference machine, build 9adb2f33ab, p99 ms: D128 day gpu 6.39 (actors 2.48, frame cpu 2.85, actors-pump 1.29, max 1.38); D128 night gpu 8.10 (actors 2.46, cpu 2.88, pump 1.38, max 1.61); D256 day gpu 8.96 (actors 4.53, cpu 4.22, pump 2.50, max 2.92); D256 night gpu 10.59 (actors 4.54, cpu 4.22, pump 2.53, max 2.55). The actors GPU share is gpu-actors plus gpu-upload p99 (tools/harness/src/trial/logs.rs): D128 day 2.606 and night 2.585 ms; D256 day 4.708 and night 4.722 ms. D128 holds every limit; D256 is about 0.72 ms over the 4 ms share by day and by night, its total gpu and main CPU within budget. trial-actors (bogling bench, unchanged) beside them: 64 and 128 held in their one run each, 256 in all three of its runs (3.9 ms of the share); 384 broke in all three of its runs and 512 in its one, on the share and system.max.

- 2a: the derivation is `core/src/actors/lod.rs#derive`, run by `Rigs::load` for every kind (a mob's GLB, a doll once assembled) in the measure pass and the fill pass alike; the levels are `Kind::lods`, and `world.actor_lod` (`from_m`, `keeps`) in client content is validated by `ClientWorldContent::validate_actor_lod` (distances grow, shares fall, each above 0 and below 1, at most three levels), read by `ContentFiles::read` and handed to `Rigs::load` by `ContentFiles::place`. Tests: lod.rs's module tests (the best grid taken where the survivor counts are not monotonic and not the first grid past the target; a one-triangle part and a quad kept whole by the fallback; a part every grid empties; zero-area source triangles with no plane and every cell's quadric finite at every grid; equal errors going to the least source vertex, not the first met; a part with no extent; a face across bones keeping its kind whole; differently coloured corners on one representative, each corner its own colour and none shared across colours; collinear representatives discarded and the larger of a repeated triangle kept; a nonfinite position or normal refused as `LoadError::Broken`; a mesh derived twice with identical values); `core/tests/actor_lod.rs` (the four base kinds: filled equals measured, derived twice with identical vertex and index values, every level triangle on one bone and no level larger than the one before); `core/tests/actor_table.rs` (a load with levels leaves the heap as it found it); `capi/tests/c_api.rs` (on the base content the measured block loads and one alignment unit less does not, with the levels of `client.json`, each level adding bytes, levels that do not fall are refused as bad content); `content/client.rs` (the validation's refusals). Footprint at freeze, base content, 2 levels (0.5, 0.25): block 2,989,120 bytes without levels, 4,211,776 with one (0.5), 4,863,744 with both, 1,874,624 more (+62.7 %), 7.25 % of the 64 MiB `content_block_budget_kib`; the c_api test prints these and checks that a block of the measured size loads and one alignment unit (64 bytes) less does not, so the fill is exactly the measure. The four kinds' part of it: 2,980,672 and 4,855,360 (1,874,688 more), from `core/tests/actor_lod.rs`; the record 8,448. Triangles by level: bogling 2,060 / 733 / 383; gorehorn 2,814 / 1,072 / 564; shambler 2,414 / 987 / 420; player 14,914 / 7,297 / 3,780. The doll's second level keeps 0.2535 of its triangles against 0.25: the parts kept whole by the fallback add to it. Not measured here: geometric error and the look, which the owner judges in play at 2b.

- 2a cost: main's CI went red at 2a (the suite but its drawn steps, 112 s of 105 s; the five runs before took 83 to 96 s). The derivation ran 84 times in one suite (42 loads, each a measure and a fill pass) at about 270 ms a pass in the test profile with two levels, 528 ms with four, 139 ms with one: about 22 CPU-seconds, over the rust tests. It was laying all 64 grids over each part once per level, though a grid's survivors do not depend on the share asked for. `derive` now evaluates the 64 grids once for all the levels, then rebuilds one candidate for each level that has a best grid, `survivors` sorts instead of mapping, and a derive of no levels (`&[]`, which most suite callers pass) returns at once, before any grid search: 147 ms a pass with two levels and 156 ms with four, the same as with one. Output unchanged: the four kinds' levels hashed over their vertex and index bits are identical before and after for the base levels, for four levels and for one, and the block sizes are equal; the lod tests pass as they were. On CI the same code swings by a quarter between runs, so the saving is not seen there: "the suite but its drawn steps" took 85 and 86 s before 2a (two runs), 88, 96 and 112 s at 2a's own commit (three), and 113, 102 and 103 s with this change (three), against its 105 s. Those CI runs were before the no-levels return. Locally the rust tests' user CPU was 3m21 at 2a and with the first form of the change, and 2m59 and 3m14 with the no-levels return (nextest, 16 cores, loaded); the derivation is about 15 CPU-seconds of it (74 passes of about 210 ms), so it is a small part of what swings.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: the suite budget's margin ("the suite but its drawn steps", 105 s) is under 20 s against CI swings of about 25 s between runs of the same code (2a's commit took 88, 96 and 112 s); two cheaper derivations remain open: a per-process cache of derived pieces, which drops the second of each measure and fill pair, and skipping coarse grids that cannot beat the best found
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
