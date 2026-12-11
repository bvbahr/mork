### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 849 | 838 | +11 |
| test-seconds | 209.8 | 205.5 | +4.2 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 21.5 | 42.0 | 25.8 |  |
| mork-server::world viewer | 8.3 | 19.8 | 10.6 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.5 | 0.5 | +0.0 |
| open | 1.4 | 3.0 | -1.7 |
| join_among | 0.4 | 0.5 | -0.1 |
| build | 9.1 | 11.5 | -2.5 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 5.0 | 6.9 | -1.9 |
| walk | 3.1 | 3.5 | -0.5 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 21.5 | 25.8 | -4.3 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 11.3 | 6.7 | +4.5 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 10.8 | 11.4 | -0.7 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.7 | 9.0 | -0.2 |
| mork-server::world viewer | 8.3 | 10.6 | -2.3 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.3 | 8.2 | +0.1 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.6 | 7.4 | +0.1 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.1 | 7.0 | +0.0 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 6.9 | 5.1 | +1.8 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 6.6 | 3.6 | +3.0 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 5.9 | 6.0 | -0.1 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.2 | -0.1 |

| added | s |
|---|---|
| mork-core content::actors::tests::a_kind_flies_only_by_a_flight_part_its_habitus_states | 0.0 |
| mork-core content::server::tests::the_devtools_are_granted_to_everyone_or_nobody_and_the_base_grants_everyone | 0.0 |
| mork-core movement::tests::a_ceiling_stops_a_flier_rising | 0.0 |
| mork-core movement::tests::a_flier_does_not_step_onto_a_ledge_and_a_walker_of_a_kind_with_no_flight_walks | 0.0 |
| mork-core movement::tests::a_flier_moves_across_at_its_flight_speed_and_a_wall_stops_it_and_it_slides_along_it | 0.0 |
| mork-core movement::tests::a_flier_rises_hangs_and_sinks_at_its_climb_speed_and_keeps_its_mode | 0.0 |
| mork-core protocol::tests::a_welcome_s_admission_the_wire_does_not_name_is_refused | 0.0 |
| mork-core protocol::tests::an_actor_s_mode_is_told_beside_its_grounding_and_incarnation_and_an_unknown_one_is_refused | 0.0 |
| mork-core protocol::tests::an_input_s_mode_is_none_or_one_the_wire_names | 0.0 |
| mork-server devtools::tests::walking_is_always_admitted_and_flight_needs_the_grant_and_a_kind_that_flies | 0.0 |
| mork-server pilot::tests::a_mode_is_chosen_once_and_inputs_that_fold_keep_the_last_any_of_them_chose | 0.0 |

No test removed.
