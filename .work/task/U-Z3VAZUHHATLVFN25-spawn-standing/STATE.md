---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'a joining player stands on its column''s highest solid voxel, buildings and edits included, on the tick it is placed: a test with a building and an edit over the spawn column shows it standing on them and never falling'
  - spawn_height_m is gone from content and code; seats still spawn in spaced columns (D-2A5WZM4ZFZPHHUAU)
  - 'a join waits for the spawn column''s chunks only as long as they take to load, with no added tick work: the join and tick-budget tests hold, and the time a join waits is reported'
  - the scripted walkers' and builders' shots still show their players standing where the server put them; CI green on the branch
---

# task/spawn-standing

## Purpose
A new player spawns standing on its spawn column's ground, buildings and edits included, instead of
dropping from a fixed height above the terrain seed's surface, which reads as a fault on every join.

## Scope
In: where a new player is placed (server/src/actors.rs#spawn_state, core/src/movement.rs#stand), the
column search it rests on (core/src/world/store.rs#ChunkStore::topmost_below), `spawn_height_m` out of
content and code, the tests and scripts that waited for a player to land.
Out: where a returning character is restored (where it was left); avoiding a built-over spawn column
(D-2A5WZM4ZFZPHHUAU: the column is a function of the seat).

## Context & constraints
The store is the world's truth: an edited chunk is held whole, and every other chunk is the terrain
seed's, which the voxel path (`block_at`) defines bit for bit. What the sim's residency will hold of
the spawn column is therefore known at the join without any chunk resident, so the player is placed
on the tick it joins and waits, standing, for its chunks before it steps (D-4CXQJOFPTWSCCYRH), as
before. Static allocation and per-build determinism hold: the search allocates nothing and reads only
the store and the seed.

### Origin
Promoted from backlog: B-BERSMNCMPEO32DWV A player spawns standing on its column's ground, not dropped from above it

### Why
The owner (2026-12-09, judging play-in-eyes): a player spawns a few metres up and drops to the ground. spawn_state places it spawn_height_m (6 m in content) above the terrain seed's surface on purpose, since that surface knows neither buildings nor edits; but a player who drops on every join reads as a fault.

### Notes
- Stand the player on the column's highest solid voxel once its chunks are resident (buildings and edits included), and spawn_height_m goes.


## Next
Held for the owner: merged 743e76eb; the calls spawn-no-wait, spawn-highest and pillar-fallback on drive-calls/2026-12-10-spawn-fetch (dert shelf, seats.md beside it) decide whether it closes as is or a follow-up changes the surface or the walled column's fallback.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: server/src/sim.rs#a_joining_player_stands_on_the_building_and_the_edit_over_its_column_and_never_falls (glass posts and mist over a generated building's roof: placed on the posts, grounded and unmoved every tick of 60, stepping within them); core/src/movement.rs#an_actor_stood_on_a_column_rests_on_the_highest_its_box_covers_and_stays_there; server/src/actors.rs#each_seat_spawns_standing_in_a_column_of_its_own_along_x
- criterion 2: spawn_height_m gone from content, code and tests (rg finds it only in .work records); seats still spawn spacing_voxels apart along x (each_seat_spawns_standing_in_a_column_of_its_own_along_x)
- criterion 3: placement waits no tick (the spawn is read from the store and the seed at admission); the player then stands until its chunks are held, as before. eight_players_join_within_the_budget (debug, deb15, load ~8): strangers welcomed within 90 ms and stepping within 1.26 s, known players welcomed within 68 ms and stepping within 102 ms; a_join_among_seven_idle_players_misses_no_tick passes alone; search cost in Harvest (perf)
- suite: mise run test at 6989cffe passed, 638 tests, 117 s of 120 (not measured). An earlier run at e8e9682e under load failed 8, of which 5 wall-clock world tests (eight_walking_players, both roof tests, a_join_among_seven, view distance walked) passed alone; the other 3 were fixed in 6989cffe
- criterion 4: doll-grounded, pitch, walkers, action and crowd 30 run in software (MORK_SOFTWARE_RENDER=1) at 6989cffe, exit 0; shots (downscaled) in the scratch folder shots/: players stand on the roof, the pitch and the pad where the server put them. CI on the branch is the lead's to run (no push from the coder)
- at 1fe94e81 (lead's merge): mise run test passed, 652 tests, 116 s of 120 (not measured); its undrawn steps took 66 s (measurement glue 4, prune 1, rust tests 42, doc 0, client linux 8, unit 0, ui analyze 0, ui 1, client asan 7, unit asan 0, ui asan 3)
- review fixes at 5e7f3e4a: the full suite under load ~15-33 failed only a_join_among_seven_idle_players_misses_no_tick (the view distance did not open within STEP_LIMIT), which passed alone twice; at 2d0be81c the six other wall-clock world tests that failed under load ~33 passed alone; scenarios 35/35; allocation's steady_ticks 5/5 with the stepping wait; pitch and walkers in software exit 0, players standing where placed; a pillar from the ground to the world's top beside the spawn found in 0.26 ms (release)
- Main merged again (314a4c6b): content rebuilt; the full suite twice under load 15-22 on 8 cores: Rust 660/662 then 658/662, the failures all world wall-clock tests (eight walking players' budget, a join among seven idle, eight opening view distances, roof darkens), each passing alone (one needed a second lone run); the steps after the Rust tests (doc tests, client/unit/ui linux, ui analyze, window smoke/ui/play, client/unit/ui asan) run one by one, all pass; walkers.sh and pitch.sh in software exit 0, players standing (shots3/).
- Merged to main as 743e76eb after CI 48506088381 on 92fd49d1 (linux and windows green, the allocation test included; non-drawn steps 89 of 105 s) and the coder's suite on the merged tree (all but world timing tests under load, each passing alone; every client step passing).
- Owner, spawn-fetch sheet: spawn-no-wait = place-at-once ('as long as we don't place them inside a block'), spawn-highest = keep-highest (revisit when spawning in a real world), pillar-fallback = next-column, to task/spawn-next-column.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-2A5WZM4ZFZPHHUAU amended at merge): D-2A5WZM4ZFZPHHUAU amended (lead): the spawn column stays a function of the seat, and a new player stands on that column's highest solid voxel over the voxel columns its box covers, buildings and edits included, found at the join in the store and the seed (server/src/actors.rs#spawn_state, core/src/movement.rs#stand); its Why's 'needs no search of the world' now reads 'no search for a column'; refs add core/src/movement.rs#stand and core/src/world/store.rs#ChunkStore::topmost_below
- [x] backlog (closed at merge 743e76eb): B-OZ6LMGI4EJ3UCC3D (spawns on its own column, not the highest ground under its collider) is done by this unit: close it at merge
- [x] backlog (both notes edited): B-VXMLRC5DXCKQLQL7's note 'can land in solid ground' no longer holds (a spawn never stands in a solid voxel); B-AIOMJ7QD6BYJOW3U's mentions of spawn_height_m are stale (the field is gone): the lead edits both notes
- [x] learning (L-7CINCS33TQ3KCZU7): a player's grounded flag is no sign the sim steps it: a new player is grounded from its first word and stalls until its chunks are held, so a test that needs held ground waits for an input applied (applied_seq) or for residency_settled, not for grounded
- [x] perf (B-UGYA4PUMRKLWXL5L): the spawn search was measured on deb15 (release, base worldgen, 20000 columns under load ~28): 290 voxel reads at p50, 491 at p99, 1591 at most per join (3x3 columns), 52 us at p50, so at most ~0.3 ms a join and ~2.3 ms for the 8 joins a tick can admit against the 8 ms p99 budget; a tower roof 9 us; a column with all 128 chunks edited 0.2 ms. Not done: column_top re-derives the surface and the plot per voxel through block_at (the voxel path's definition), which a per-column path could cut by about two thirds; left, as joins are rare and bounded by pending_joins. No measured run on the reference machine.
- [x] learning (L-K4KMHLRHVYSYNFWS): the test world is nowhere flat for a walk (no 7 by 16 voxel patch within 64 of the origin) and floats small rocks, one over the origin: a scenario whose walk means a shape of ground makes it (support::level), rather than relying on where its player spawns
- [x] decision (owner: next-column; to task/spawn-next-column, which amends D-2A5WZM4ZFZPHHUAU): a spawn whose covered columns have no room for the box anywhere over the seed's ground (a pillar to the world's top beside it) stands the player on the world's floor, stuck in rock; recommended instead: the next column along x with room, which moves the spawn column off D-2A5WZM4ZFZPHHUAU's function of the seat

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 a new player stands on its spawn column's highest solid voxel over the box it covers, found in the store and the seed at the join (ChunkStore::topmost_below, movement::stand); spawn_height_m gone
- 2026-12-10 the suite failed 12 tests: the test world floats a rock a few voxels across over the origin, which seat 0 (and seats 4 and 6 at 32 apart) now stood on and walked off; the test set's spawn row moves to z 9, where no rock floats over any seat's ground at the tests' spacings
- 2026-12-10 the scenarios that need held ground wait for the player to step (ScriptedClient::stepping, an input stamped inside the lead, not late on a busy host); the ledge walk levels its ground (support::level), as the test world is nowhere flat for long
- 2026-12-10 review fixes: stand searches down for room for the box inside the world (a roof at the top puts the player under it; a pillar to the top in a covered column, the world's floor), spawn_state caches each column's search and goes no lower than the seed's ground (pillar case 0.26 ms release); the headless client and the tests that need a stepping player wait for an applied input; the test spawn row moves to z -24, where every seat at 32, 4 and 2 apart stands on ground, tested; an ignored test prints the shipped seats' heights
- 2026-12-10 Merged main (314a4c6b, task/first-person): the scripted key hold moved into walk_script/walk_step on main; it now also waits for the first input applied, so headless_main's own hold went.
- 2026-12-10 phase execute → finalize
