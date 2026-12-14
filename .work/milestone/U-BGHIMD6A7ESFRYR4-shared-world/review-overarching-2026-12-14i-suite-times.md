### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 1223 | 1216 | +7 |
| test-seconds | 232.7 | 289.6 | -57.0 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 25.4 | 42.0 | 32.2 |  |
| mork-server::world viewer | 10.0 | 19.8 | 10.7 |  |
| mork-server::scenarios walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 19.5 | 30.0 | 20.0 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.6 | 0.6 | +0.0 |
| open | 1.0 | 3.5 | -2.6 |
| join_among | 0.5 | 1.0 | -0.4 |
| build | 9.0 | 12.3 | -3.3 |
| hunt | 2.2 | 2.2 | +0.0 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 6.7 | 7.1 | -0.4 |
| walk | 3.1 | 3.4 | -0.3 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 25.4 | 32.2 | -6.8 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 20.2 | 21.0 | -0.8 |
| mork-server::scenarios walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 19.5 | 20.0 | -0.4 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 19.3 | 19.7 | -0.4 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 13.0 | 13.0 | +0.0 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 10.5 | 11.4 | -0.9 |
| mork-server::world viewer | 10.0 | 10.7 | -0.7 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.8 | 9.0 | -0.2 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 8.1 | 9.7 | -1.7 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 7.9 | 7.7 | +0.2 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.5 | 7.8 | -0.3 |

| added | s |
|---|---|
| mork-capi state::tests::told_actors_holds_last_complete_frame_when_pump_cap_splits_frame | 0.0 |
| mork-harness::bin/mork-harness window::tests::display_line_and_render_path_match_env_sh_text | 0.0 |
| mork-harness::bin/mork-harness window::tests::gpu_power_reads_sorted_render_nodes_and_handles_missing_files | 0.0 |
| mork-harness::bin/mork-harness window::tests::view_timing_and_guards_derive_window_deadlines_and_play_hold | 0.0 |
| mork-harness::bin/mork-harness window::tests::view_timing_rejects_malformed_view_json | 0.0 |
| mork-harness::bin/mork-harness window::tests::xrandr_parser_reads_active_mode_and_strips_markers | 0.0 |
| mork-harness::bin/mork-harness window::tests::xset_sleep_check_detects_dpms_states | 0.0 |

No test removed.
