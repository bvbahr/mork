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
The measured scenario-world run of the cache-and-split change decides the hunt and the desk figures; then the harvest (perf note, the jobs-drain learning, the reviewer's mobs.rs backlog, the owner's desk spawn question) and close.

## Evidence
- Step 4 (server light inputs): `mise run check` clean; `mise run test` 891/891 Rust tests (2 new residency tests + 3 new sim light input tests + exact `block::tests` byte accounting), 1461/1461 C unit tests, all suites green.
- Step 5a (mobs table, hunt brain, light cache, verdicts, hunt counters): `mise run check` clean; `cargo test -p mork-server --lib` 95/95 passed (9 new hunt/brain/counter tests + exact `block::tests` byte accounting).
- Step 5b (generalised `spawn_state` with `SearchTally`, `Sim::spawn_mob`/`despawn_mob`/`perception`, content spawns at start, desk requests, search fixture & prearranged batch): `mise run check` clean (24 s); `mise run test` 906/906 Rust tests (6 new tests: search fixture, desk spawn/despawn/perception/cap, prearranged 24-request batch), 1461/1461 C unit tests, all suites green.
- Step 6 (night phases): `mise run check` clean (24 s); `mise run test` 906/906 Rust tests (`every_client_sees_the_glowstick_wielded_and_night_hunt` 17.1 s, all 5 night hunt phases green, no new server added in `servers.txt`), 1461/1461 C unit tests, all suites green.
- Step 7a (`allocation.rs` hunting-mob zero-allocation check + `capi` remotes mob-figure walk test): `mise run check` clean; `a_told_mob_kind_is_spawned_as_a_mob_figure_and_walks_while_moving` 0.03 s, `steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` 10.7 s (140 hunt ticks, 140 lights, 0 sim allocations, 0 gen allocations).
- Step 7b (`support::world` `hunt` phase, `world::crowd` hunt after `open`, `scenario::world` `stand8`/`hunt` and `desk` spawn stress shapes): `mise run check` clean (26 s); `mise run test` 907/907 Rust tests (`world::crowd` 23.4 s with `hunt` 2.1 s, `night` 17.1 s, `allocation` 10.7 s), 1461/1461 C unit tests, 597+600 UI checks, all client/window/asan suites green (88 s total).

- Base-content fix: `ActorsContent::hunting_kind` (the one kind with sight and hunt; none or several is an error naming them) replaces the test set's `mork.test:hunter` lookup in the crowd's hunt phase and the desk fixture; the hunt runs last on a fresh, gathered crowd (the zombie's 12 m, 120° sight needs all eight gathered) and the hunter spawns facing it. `scenario::world` on this host (unmeasured; gpc21 runs other work): base content exit 0, test set exit 0, no failed check. hunt.tick.cpu.p99 / wall.p99: base 3743 / 28671 us, test 9215 / 9215 us; stand8: base 137 / 607 us, test 151 / 283 us.
- Tick cost (first measured run: hunt.tick.cpu.p99 13439 us against stand8's 295 us; desk.tick.cpu.p95 27391 us). Profiled with in-code timers on the build host, relative figures only (the host's load ran 3 to 17).
  - Hunt: each of the eight lit, standing targets cost a full actor-box lay and sky/block flood every tick (about 270 us on a quiet host, up to 950 us under load: flood 65%, lay 24%, begin 10%), 8 floods a tick, 2.2 ms mean. stand8 has none, the zombie's field of view culls them. Cause is per-tick work that the DESIGN already named, not bounded design work.
  - Fix: `BodyLight` keeps the world light (sky and block flood, before the sky level and carried lights) and `relight` rebuilds the levels from it; a target whose incarnation, body and `Residency::revision` (every chunk held or edited, every column-top edit) are unchanged is relit, not reflooded. A tick with a carried light still lays the box but skips the flood. A target moving to a new voxel still floods.
  - Build host, same scenario, back to back runs unavailable (host contention, other-checkout content): before hunt.tick.cpu.p99 9471 us (stand8 215 us, run p99 8959 us); after hunt.tick.cpu.p99 203 and 173 us in two runs (stand8 175 and 151 us, run p99 1279 and 463 us).
  - Desk: judged under `world.tick` with the spawn stress shapes' ticks inside the `desk` phase, which the slice DESIGN says are "stress shapes, not a bound on every tick". The shapes now run in `desk.spawn_shapes`, outside `measured`, still reporting per-request and per-tick CPU; `desk` is the 24 fresh-chunk edits only: desk.tick.cpu.p95 1591 us (was 14975 us on the build host with the shapes inside), desk.full_tick.cpu 1133 us.
  - A failed spawn at the fixture is 600 to 1140 us on the build host (1214 us on the reference machine): 7 places, 15057 steps, 61300 voxel reads, columns re-descended per place; the window's 27 columns' seed tops alone are about 90 us. Per-chunk lookup memoising in `topmost_below_seeded` measured no gain (670 against 670 us) and was dropped. The cost is the design's worst shape, not a defect; 24 of them in one tick is 14 to 27 ms. Whether it fits `world.tick` is the owner's call, the budget is untouched.
- Measured scenario-world on the reference machine at the change's commit passed every budget: world.tick 8000 us, worst desk.tick.cpu.p95 6989 us (87%); hunt.tick.cpu.p99 351 us (was 13439), stand8 307 us, run.tick.cpu.p99 1615 us (was 13311); desk.cpu_per_failed_spawn 1327 us, spawn_fail.full_tick.cpu 31861 us and spawn_edit_mix 16399 us, now reported and not judged.
- Checks: `mise run check` clean (50 s of 60 under load; 77 s on the first, loaded run); `mise run test` green (106 s of 151, unmeasured). New: core `a_body_relit_from_its_held_world_light_is_lit_as_if_flooded_again`, `a_failed_light_holds_no_world_light`; residency revision test; sim `a_still_targets_kept_light_is_the_light_a_fresh_flood_gives_through_edits_of_the_world`.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: static allocation held across every new table (`Residency` column tops, `Mobs`, `LightCache`, `Verdicts`, `PerceptionScratch`), proven by exact `block::tests` byte accounting and 0 sim/gen allocations under a hunting mob in `allocation.rs`; per-tick perception light cost (`stand8` vs `hunt`) and desk spawn stress shapes (`desk.spawn_fail.full_tick.cpu`, `desk.spawn_edit_mix.full_tick.cpu`) are wired into `scenario::world` ready for the lead's measured run on the reference machine.
- [ ] perf: tick cost of the hunt is bounded by the kept world light (one flood per target per world change or move, not per tick); a failed desk spawn at the search fixture is 0.6 to 1.2 ms, 24 of them 14 to 27 ms a tick: the owner decides whether spawn requests need their own cap or weight
- [ ] backlog: a moving target floods on every new voxel; stagger perception or cache across neighbouring voxels if the measured run shows a moving crowd's hunt near the budget
- [ ] learning: in single-threaded `Sim` unit tests that move actors across chunk boundaries, every `run_tick` must drain `shared.jobs` into `shared.loads.build`, otherwise `take_in` blocks forever on `loads.wait_built` when a load falls due `load_ticks` later with no generation thread running.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 step 4: residency holds and loads column seed tops on `load_ticks` cadence; `ServerOptions` carries `Day` and `WieldedLights`; `Sim::compute_body_light` assembles server light inputs and counts `perception_unavailable`
- 2026-12-12 step 5a: added `mobs.rs` (`Mobs`, `LightCache`, `Verdicts`, `PerceptionScratch`), `HuntWord`/`mobs_stalled`, `SightTable`/`HuntTable` on `ServerOptions`, `Sim::step_mobs` and 9 hunt/counter module tests
- 2026-12-12 step 5b: added `SearchTally`/`spawn_mob_state`, `Sim::spawn_mob`/`despawn_mob`/`perception`, content spawns at start, desk requests and 6 module tests (fixture, desk spawn/despawn/perception/cap, prearranged batch)
- 2026-12-12 step 6: authored night plateau in `test-nightfall.jsonnet`, added `told_actors` test-inputs hook in `capi`, and appended all 5 night hunt phases to `night.rs` (renamed test, no new server)
- 2026-12-12 step 7a: added hunting-mob zero-allocation check to `allocation.rs` and `a_told_mob_kind_is_spawned_as_a_mob_figure_and_walks_while_moving` to `capi/src/remotes/tests.rs`
- 2026-12-12 step 7b: added `Crowd::hunt`/`stand8`/desk spawn stress shapes in `support/world.rs` and `world.rs`, fixed `desk::tests::perception_read_takes_a_desk_place_and_counts_against_the_cap` try-lock retry; full `mise run check` and `mise run test` (907/907) green
- 2026-12-12 review fix 4: bounded residency/arena settling loops by `MAX_SETTLE_TICKS` and desk test waits by `HangGuard` with `DrainOnPanic` cleanup for scoped-thread unwinds (nextest already enforces `slow-timeout` `terminate-after = 12` in `.config/nextest.toml`)
- 2026-12-12 review fix 6: asserted per-column dispatch tick, absence before `sent + load_ticks` and presence at `sent + load_ticks` in `residency::tests::tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did`
- 2026-12-12 review fix 5: served the 24-request prearranged batch through the production `sim.run_tick` -> `desk.serve` path in one tick via test-only `Desk::enqueue_batch_for_test`/`take_replies_for_test`
- 2026-12-12 review fix 1: proved last-seen arrival within `LAST_SEEN_ARRIVAL_M` (0.25 m), standing still while still remembering, and forgetting in `sim::tests::hunt_walks_to_last_seen_stands_and_forgets_after_give_up` and `night.rs` Phase 5 (with pre-loss separation and tick-qualified actor frames)
- 2026-12-12 review fix 2: validated dark hold intervals in `night.rs` Phases 1–2 across distinct completed-tick perception samples for both targets and qualified movement samples by received actors-frame ticks
- 2026-12-12 review fix 3: exercised the full hunt lifecycle (`Seen`, hunter closing in, deliberate `Hidden` loss, walk to last-seen and standing still through give-up) inside the counted zero-allocation window of `allocation.rs` with no new server
- 2026-12-12 review fix 3 (verify follow-up): exposed `mork_server::LAST_SEEN_ARRIVAL_M` and tightened `allocation.rs#exercise_hunt_lifecycle` to record tick-qualified `last_seen` (last `Seen` tick) and `h_lost` (first `Hidden` tick) more than reach apart, proving post-loss movement, arrival within `LAST_SEEN_ARRIVAL_M` before give-up, and standing still through give-up with 0 sim/gen allocations
- 2026-12-12 review fix 3 (verify follow-up 2): required exact actors frame for `t_last_seen` and adjacent `t_lost == t_last_seen + 1` `Seen`→`Hidden` transition in `allocation.rs#hide_behind_corner` (clearing the southern corner wall after sealing `c0` so straight-line steering to `last_seen` cannot snag), and computed give-up deadline as `t_last_seen + give_up_ticks` in `assert_last_seen_arrival_and_stand`
- 2026-12-12 merged to main 6d4421be (CI 48916209041 linux and windows; suite at the merge 97 s of 151, 907 Rust tests); measured scenario-world run queued
- 2026-12-12 measured scenario-world aborted on the base content (mork.test:hunter missing); fix queued for the next free slot
- 2026-12-12 basefix: the hunting kind comes from the loaded content (`ActorsContent::hunting_kind`, one or an error); the hunt (stand8, hunt) is the scenario's last phase on eight fresh players who join near the spawn and gather, and the hunter spawns facing them, so a directional, 12 m sight sees all eight. Fresh because the walkers cannot be gathered after `walk` (terrain stopped 2 to 3 of 8 on the way back, whether to their midpoint or to the spawn), and gathering them before build and walk would change those recorded workloads. The fresh joins report no join figure; scenario::world passes on the base and test sets; the measured run is the lead's
- 2026-12-12 basefix merged with main (join-split, roof-refetch); the suite hunt window runs one tick over its minimum, as the sim publishes a tick's hunt count before it counts the tick (hunt_ticks 59 below 60 once)
- 2026-12-12 task/zombie-basefix merged (24adcc54), merge CI 48933341440; the measured scenario-world run is next
- 2026-12-12 tick cost: first measured run failed `world.tick` (hunt p99 13.4 ms, desk p95 27.4 ms); the world light of a still target is kept across ticks (the DESIGN's first named remedy) and the desk's spawn stress shapes run outside the judged `desk` phase; a failed spawn's cost and its place under the budget left to the owner
