---
phase: finalize
parent: U-45X757YODQ7ARBVM
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'content: zombie_1, the test hunter, sight/hunt fields, seen_from_level and seen_range_at_threshold, and the per-kind range table load and are validated (PLAN 1.1 tests pass)'
  - core gains the line-of-sight query, agreeing with Beam::light_at, the beam's tests unchanged (PLAN 1.2)
  - core perception answers unavailable / out of sight / dark / hidden / seen in DESIGN's order, with every PLAN 1.3 case tested, the field-edge case included
  - mise run check and mise run test pass on the branch; CI linux and windows green
---

# task/zombie-sight

## Purpose
Steps 1-3 of slice/zombie's task 1 (PLAN.md): the zombie's content, the line-of-sight query and core perception, the pure-core half of the tracer, cut at the plan's own seam so the server half builds on a reviewed base.

## Scope
In: PLAN.md task 1 steps 1, 2, 3 (content, line of sight in `core/src/world/cone.rs`, pure-core perception).
Out: PLAN.md task 1 steps 4-8 (server light inputs, mobs table, hunt, desk requests, night/world phases, demo deploy) and tasks 2-5.

## Context & constraints
- Follows `.work/slice/U-45X757YODQ7ARBVM-zombie/DESIGN.md` and `PLAN.md`.
- Pure core only; no server behavior added; `OpacityBox::walk` and beam tests stay untouched.

## Next
Ready for review and CI (steps 1-3 complete; server half comes in a later unit).

## Evidence
- Step 1 (Content, commit `85885574`): `mise run check` clean (29 s); `mise run test` passed (870 Rust tests, 8 doc tests, 1461 C checks, 43 content sets compiled and validated).
  - `core/src/content/actors/tests.rs`: `sight_and_hunt_bounds_and_thresholds_are_validated`, `sight_range_table_scales_from_threshold_to_full_light`, `base_and_test_sets_load_with_zombie_and_hunter`.
  - `core/src/content/server.rs`: `mob_spawns_are_validated_and_ordered_by_key`.
- Step 2 (Line of sight, commit `637c52b5`): `mise run check` clean (58 s); `mise run test` passed (871 Rust tests, 8 doc tests, 1461 C checks).
  - `core/src/world/cone.rs`: `line_of_sight_clear` over `Walk::new(from, to).clear(frame, opaque)`; `OpacityBox::walk` and existing beam tests untouched.
  - `core/src/world/cone/tests.rs`: `line_of_sight_clear_agrees_with_beam_light_at_on_cases_ends_and_ties`.
- Step 3 (Perception in core): `mise run check` clean (30 s); `mise run test` passed (884 Rust tests, 8 doc tests, 1461 C checks linux + asan, 597/600 UI checks).
  - `core/src/world/light.rs`: `ActorBox::begin_from`, `flood_world`, `voxel_light`, `flood_carried`.
  - `core/src/world/perception.rs`: `BodyLight` (365-byte packed nibbles), `Viewer`, `Verdict`, `perceive`.
  - `core/src/world/perception/tests.rs`: 13 tests covering every PLAN 1.3 case (threshold & below, per-voxel range, out-of-sight cull without light, opaque wall hidden, unheld chunk walk, unavailable box chunk/tops & above-world-top lit, own & other carrier lights, beam lit/blocked, lit-hidden vs dark-visible, FOV-edge straddle, noon full range, base night open/overhang/cave, candle vs glowstick).
- Review (astra): merge after the Musts; M1, M2, S1, S2, N1 fixed in 2da3a840..6bd49768, verified fixed with no new defects (verify verdict: merge). CI: 48893104985 (85885574..90c04b03) and 48895704239 (6bd49768) green, linux and windows. mise run test on the branch: 886 Rust tests passed, 0 failed.

## Harvest
- [x] perf: pure-core half of task 1 (steps 1-3) adds no tick-path allocations: `SightRanges` is built once at load, `BodyLight` packs 729 nibbles into 365 bytes with no heap allocation, `ActorBox::begin_from`/`flood_carried` reuse existing buffers, and `Viewer::in_range_and_fov` culls out-of-sight targets before light is computed; full tick performance is measured in the server half of task 1 (`scenario-world`).

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 step 1 (content): added sight/hunt, seen_from_level/seen_range_at_threshold, SightRanges/SightTable, world.mobs, zombie_1 and test hunter; check and test green
- 2026-12-11 step 2 (line of sight): added line_of_sight_clear in world::cone over Walk, verified against Beam::light_at; check and test green
- 2026-12-11 step 3 (perception in core): added ActorBox multi-source carried flood and per-voxel reads, BodyLight, Viewer, Verdict, perceive and 13 module tests; check and test green
- 2026-12-11 review M1: shared Body::box_chunks overlap in ActorBox::begin_from and BodyLight::compute so only intersecting columns and chunks are requested, with aligned-box and missing-input regressions
- 2026-12-11 review M2: resolved world.mobs at load into Copy MobSpawn records, split Copy ServerConfig for ServerOptions (restoring Copy and Server::start by value), sized MobSpawns in Block from capacity.mob_room() and accounted for it in Block::bytes with non-empty spawn coverage
- 2026-12-11 review S1: asserted exact diagnostics for bad spawn key, x, z and heading bounds with an identical valid control in content::server tests
- 2026-12-11 review S2: added mixed-level and exact-boundary per-voxel range tests, held-start intermediate-unheld walk test, and 9x9x9 BodyLight nibble-packing/reuse round-trip test
- 2026-12-11 review N1: replaced discarded setup comments in perception fixture tests with the actual geometry
- 2026-12-12 phase execute → finalize
