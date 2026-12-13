### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 1068 | 1064 | +4 |
| test-seconds | 221.7 | 281.6 | -60.0 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 26.3 | 42.0 | 35.8 |  |
| mork-server::world viewer | 9.9 | 19.8 | 10.4 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.5 | 0.6 | -0.1 |
| open | 1.0 | 3.4 | -2.4 |
| join_among | 0.4 | 0.6 | -0.2 |
| build | 8.9 | 12.6 | -3.7 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |
| hunt | 2.2 | 2.2 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 6.6 | 7.1 | -0.5 |
| walk | 3.1 | 3.2 | -0.1 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 26.3 | 35.8 | -9.5 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 18.3 | 19.0 | -0.6 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 17.8 | 18.4 | -0.6 |
| mork-server::scenarios walk::a_player_predicted_over_each_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 11.6 | 11.3 | +0.3 |
| mork-server::world viewer | 9.9 | 10.4 | -0.4 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.8 | 9.2 | -0.4 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.1 | 8.5 | -0.4 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.4 | 7.7 | -0.3 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 6.9 | 6.7 | +0.2 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 6.0 | 6.2 | -0.2 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.3 | -0.2 |

| added | s |
|---|---|
| mork-capi remotes::tests::a_mob_told_chasing_takes_the_aggravated_stance_and_leaves_it_when_told_not | 0.0 |
| mork-core protocol::tests::an_actor_s_chase_stance_rides_the_top_bit_of_its_last_build_s_kind_byte | 0.0 |
| mork-server actors::tests::an_actor_is_told_chasing_as_it_is | 0.0 |
| mork-server sim::tests::a_hunter_is_chasing_while_it_holds_a_target | 0.1 |

No test removed.
