### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 1467 | 1466 | +1 |
| test-seconds | 325.4 | 334.7 | -9.3 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 28.8 | 42.0 | 32.1 |  |
| mork-server::world viewer | 13.8 | 19.8 | 10.4 | over main's median |
| mork-server::scenarios walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 19.7 | 30.0 | 20.3 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 1.0 | 0.6 | +0.4 |
| open | 2.0 | 3.6 | -1.7 |
| join_among | 1.0 | 0.9 | +0.1 |
| build | 10.4 | 12.5 | -2.2 |
| hunt | 2.2 | 2.2 | +0.0 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 9.7 | 7.0 | +2.8 |
| walk | 3.8 | 3.2 | +0.7 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 28.8 | 32.1 | -3.4 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 23.9 | 21.3 | +2.6 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 20.6 | 21.4 | -0.8 |
| mork-server::scenarios walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 19.7 | 20.3 | -0.6 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 18.8 | 18.9 | -0.2 |
| mork-server::world viewer | 13.8 | 10.4 | +3.4 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 13.1 | 16.0 | -2.9 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 9.0 | 8.7 | +0.3 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 8.3 | 9.7 | -1.4 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.7 | 7.6 | +0.1 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 5.7 | 8.0 | -2.2 |
| mork-server::scenarios keys::a_player_who_comes_back_stands_where_they_left_and_a_new_player_at_the_spawn | 5.1 | 5.1 | +0.0 |

| added | s |
|---|---|
| mork-capi remotes::tests::a_remote_that_teleports_is_drawn_where_told_at_once_and_one_that_walks_is_eased | 0.1 |

No test removed.
