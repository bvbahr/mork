---
phase: execute
parent: U-45X757YODQ7ARBVM
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - 'every PLAN 1.4-1.7 test passes: residency and sim light inputs, the mobs and hunt module tests, the desk spawn/remove/perception reads, the night phases, the crowd''s hunt phase, allocation.rs and the capi remotes test'
  - mise run check and mise run test pass on the branch; CI linux and windows green
  - scenario-world carries stand8 and hunt, and the desk phase's spawn stress shapes, ready for the lead's measured run
---

# task/zombie-hunt

## Purpose
Steps 4-7 of slice/zombie's task 1 (PLAN.md): the server's light inputs, the mobs table with the hunt and spawning, the night phases and the shared world's hunt phase with the client, on the core merged at 5dd55a9c. The measured run and step 8 (play) are the lead's.

## Scope
In: PLAN 1.4 (server light inputs), 1.5 (mobs table, hunt, spawning, desk spawn/despawn/perception read, search fixture), 1.6 (night phases), 1.7 (shared world hunt phase, desk stress shapes, allocation test, capi remotes test).
Out: measured deploy run (`mise run deploy …`) and step 8 (demo server play); lead owns both.

## Context & constraints
Steps 1–3 merged on main (`5dd55a9c`): `core/src/world/perception.rs`, `core/src/world/cone.rs#line_of_sight_clear`, `core/src/content/server.rs#MobSpawn`, `server/src/block.rs#MobSpawns`.
Static allocation (D-PSG42SGCEEZ762OS): all tables sized from capacities in `Block::allocate` and counted in `heap_bytes` / `block::tests`. No allocation on the tick path. No new server added (`server/tests/servers.txt`).

## Next
Step 7b: the shared world's `hunt` phase (`support::world`, `world::crowd`, `scenario::world` with `stand8`/`hunt` and desk spawn stress shapes).

## Evidence
- Step 4 (server light inputs): `mise run check` clean; `mise run test` 891/891 Rust tests (including 2 new residency tests + 3 new sim light input tests + exact `block::tests` byte accounting), 1461/1461 C unit tests, client/UI/window suites green.
- Step 5a (mobs table, hunt brain, light cache, verdicts, hunt counters): `mise run check` clean; `cargo test -p mork-server --lib` 95/95 passed (9 new hunt/brain/counter tests + exact `block::tests` byte accounting).
- Step 5b (generalised `spawn_state` with `SearchTally`, `Sim::spawn_mob`/`despawn_mob`/`perception`, content spawns at start, desk requests, search fixture & prearranged batch): `mise run check` clean (24 s); `mise run test` 906/906 Rust tests (6 new tests: search fixture, desk spawn/despawn/perception/cap, prearranged 24-request batch), 1461/1461 C unit tests, all suites green.
- Step 6 (night phases): `mise run check` clean (24 s); `mise run test` 906/906 Rust tests (`every_client_sees_the_glowstick_wielded_and_night_hunt` 17.2 s, all 5 night hunt phases green, no new server added in `servers.txt`), 1461/1461 C unit tests, all suites green.
- Step 7a (`allocation.rs` hunting-mob zero-allocation check + `capi` remotes mob-figure walk test): `mise run check` clean; `a_told_mob_kind_is_spawned_as_a_mob_figure_and_walks_while_moving` 0.03 s, `steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` 10.72 s (140 hunt ticks, 140 lights, 0 sim allocations, 0 gen allocations).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: step 4 adds 1 KB per resident column (`resident_columns_per_player * players`) and `ColumnTops` per load slot, all statically allocated in the block; tick-path light cost will be measured in step 7's `scenario-world` hunt phase.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 step 4: residency holds and loads column seed tops on `load_ticks` cadence; `ServerOptions` carries `Day` and `WieldedLights`; `Sim::compute_body_light` assembles server light inputs and counts `perception_unavailable`
- 2026-12-12 step 5a: added `mobs.rs` (`Mobs`, `LightCache`, `Verdicts`, `PerceptionScratch`), `HuntWord`/`mobs_stalled`, `SightTable`/`HuntTable` on `ServerOptions`, `Sim::step_mobs` and 9 hunt/counter module tests
- 2026-12-12 step 5b: added `SearchTally`/`spawn_mob_state`, `Sim::spawn_mob`/`despawn_mob`/`perception`, content spawns at start, desk requests and 6 module tests (fixture, desk spawn/despawn/perception/cap, prearranged batch)
- 2026-12-12 step 6: authored night plateau in `test-nightfall.jsonnet`, added `told_actors` test-inputs hook in `capi`, and appended all 5 night hunt phases to `night.rs` (renamed test, no new server)
- 2026-12-12 step 7a: added hunting-mob zero-allocation check to `allocation.rs` and `a_told_mob_kind_is_spawned_as_a_mob_figure_and_walks_while_moving` to `capi/src/remotes/tests.rs`
