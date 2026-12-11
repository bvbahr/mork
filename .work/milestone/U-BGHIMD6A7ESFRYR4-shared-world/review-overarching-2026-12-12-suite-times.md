`scripts/suite-times.sh` on the build host, over the junit of `mise run test` at 6b4de914's code (the worktree at 9d1ddadb, which adds one project Log line; unmeasured: "the suite took 105 s of its 151 s budget", time not judged; exit 0), 2026-12-12. Main's newest passing run gh listed was 257c58ac's (48893180001), after task/beam's merge and before task/zombie-sight's, so "main" below holds beam's tests, and "added" lists zombie-sight's 20 only. Against review 41's run the range adds 31 tests that run (886 against 855) and one skipped (9 against 8). The test-seconds rose by 39.1 while the 20 added take 0.1 s together: the rise is spread over unchanged tests, among them two source-hashing tests in `mork-core` (identity 4.6 s against 1.0, protocol 3.7 against 1.0) and the lossy-link and roof scenarios, on a build host loaded by other agents' work, so it is the host's. The build host's steps: rust tests 35 s, window ui 24, window without assets 14, client linux 6, client asan 6, window play 5, measurement glue 4, unit asan 3, the rest at most 2 each.

Tests the range changes, by hand from the diff, as suite-times compares only with 257c58ac:
- added by task/zombie-sight (20, in the table below): perception 15 (`core/src/world/perception/tests.rs`), line of sight 1 (`core/src/world/cone/tests.rs`), actors content 3, server content 1;
- added by task/beam (11, already in main's run): the cone light, its box and walk (`core/src/world/cone/tests.rs`), the cone light's content (`core/src/content/items/tests.rs`) and the beams' jobs in the replica (`core/src/replica.rs`);
- added by task/pump-worst: `actors_pump::bench` in `server/tests/world.rs`, `#[ignore]`, a measurement run by name through `scripts/world.sh`, so 9 skipped;
- extended: `scripts/measure-test.sh`'s header only (review 41's finding 6);
- removed: none.

### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 886 | 866 | +20 |
| test-seconds | 241.8 | 202.7 | +39.1 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 23.6 | 42.0 | 26.1 |  |
| mork-server::world viewer | 11.4 | 19.8 | 10.3 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.6 | 0.5 | +0.1 |
| open | 2.2 | 2.9 | -0.7 |
| join_among | 0.6 | 0.6 | +0.0 |
| build | 10.0 | 11.8 | -1.8 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 7.5 | 6.5 | +1.1 |
| walk | 3.7 | 3.6 | +0.1 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 23.6 | 26.1 | -2.5 |
| mork-server::world viewer | 11.4 | 10.3 | +1.1 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 11.1 | 11.3 | -0.2 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 9.5 | 8.4 | +1.1 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 9.0 | 8.9 | +0.1 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 8.0 | 7.4 | +0.5 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.1 | 7.1 | +0.0 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 6.6 | 6.6 | +0.0 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 6.2 | 5.4 | +0.8 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 6.0 | 6.0 | +0.0 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 5.7 | 6.2 | -0.5 |
| mork-server::night night_falls_on_the_servers_clock | 5.2 | 5.2 | -0.1 |

| added | s |
|---|---|
| mork-core content::actors::tests::base_and_test_sets_load_with_zombie_and_hunter | 0.0 |
| mork-core content::actors::tests::sight_and_hunt_bounds_and_thresholds_are_validated | 0.0 |
| mork-core content::actors::tests::sight_range_table_scales_from_threshold_to_full_light | 0.0 |
| mork-core content::server::tests::mob_spawns_are_validated_and_ordered_by_key | 0.0 |
| mork-core world::cone::tests::line_of_sight_clear_agrees_with_beam_light_at_on_cases_ends_and_ties | 0.0 |
| mork-core world::perception::tests::aligned_box_only_requests_intersecting_columns_and_chunks | 0.0 |
| mork-core world::perception::tests::base_night_open_overhang_and_cave | 0.0 |
| mork-core world::perception::tests::behind_opaque_voxel_is_hidden_with_light_computed | 0.0 |
| mork-core world::perception::tests::beyond_full_range_or_outside_fov_is_out_of_sight_without_computing_light | 0.0 |
| mork-core world::perception::tests::body_light_packs_maximum_9x9x9_body_and_reuses_for_smaller_body | 0.0 |
| mork-core world::perception::tests::brighter_carried_light_is_seen_from_further_candle_vs_glowstick | 0.0 |
| mork-core world::perception::tests::each_voxel_level_decides_its_own_range | 0.1 |
| mork-core world::perception::tests::lit_at_threshold_is_seen_within_scaled_range_and_below_threshold_is_never_seen | 0.0 |
| mork-core world::perception::tests::lit_by_a_beam_and_dark_when_beam_is_blocked | 0.0 |
| mork-core world::perception::tests::lit_only_by_own_carried_light_or_another_carrier | 0.0 |
| mork-core world::perception::tests::lit_voxel_hidden_while_visible_voxel_is_dark | 0.0 |
| mork-core world::perception::tests::noon_sky_over_open_ground_is_seen_at_full_range | 0.0 |
| mork-core world::perception::tests::target_straddling_fov_edge_dark_inside_and_lit_outside_is_not_seen | 0.0 |
| mork-core world::perception::tests::unheld_in_world_box_chunk_is_unavailable_and_box_above_world_top_is_lit | 0.0 |
| mork-core world::perception::tests::walk_into_unheld_chunk_is_blocked | 0.0 |

No test removed.
