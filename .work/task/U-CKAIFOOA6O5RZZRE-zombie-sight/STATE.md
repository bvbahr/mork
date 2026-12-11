---
phase: execute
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
Step 2: Line of sight query in `core/src/world/cone.rs`.

## Evidence
- Step 1 (Content): `mise run check` clean (29 s); `mise run test` passed (870 Rust tests, 8 doc tests, 1461 C checks, 43 content sets compiled and validated).
  - `core/src/content/actors/tests.rs`: `sight_and_hunt_bounds_and_thresholds_are_validated`, `sight_range_table_scales_from_threshold_to_full_light`, `base_and_test_sets_load_with_zombie_and_hunter`.
  - `core/src/content/server.rs`: `mob_spawns_are_validated_and_ordered_by_key`.

## Harvest
- [ ] perf: pure-core step 1 (content schemas and per-kind `SightRanges` table built once at load, no tick-path cost); full tick performance is measured in the server half of task 1.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 step 1 (content): added sight/hunt, seen_from_level/seen_range_at_threshold, SightRanges/SightTable, world.mobs, zombie_1 and test hunter; check and test green
