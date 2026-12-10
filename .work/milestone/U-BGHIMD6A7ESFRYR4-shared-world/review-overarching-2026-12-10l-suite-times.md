# Suite times for overarching review 34

`scripts/suite-times.sh` on the junit of the measured suite run at 118c53ba (fix/review-34, the build host, 76 s of 120, judged), against main's passing CI runs 48660909159 (994d4231), 48654294801 (5c80afbf) and 48650369391 (c7d89471); 48644811613 and 48632423391 kept no test times. Its output follows unchanged.

### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 3 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 796 | 782 | +14 |
| test-seconds | 201.3 | 220.6 | -19.3 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world eight_walking_players_hold_the_tick_budget_and_the_steady_rate | 13.7 | 14.0 | -0.3 |
| mork-server::world dig::eight_players_building_at_every_tick_hold_the_tick_budget | 11.7 | 11.7 | +0.0 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads_and_grow_no_network_heap | 10.7 | 10.8 | -0.1 |
| mork-server::world the_client_view_distance_walked_in_a_straight_line_holds_the_budgets | 9.9 | 11.7 | -1.7 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.7 | 8.7 | +0.0 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.4 | 10.6 | -2.2 |
| mork-server::world a_join_among_seven_idle_players_misses_no_tick | 7.7 | 11.4 | -3.7 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.7 | 8.2 | -0.5 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.1 | 7.1 | +0.1 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 5.9 | 5.9 | +0.0 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 5.6 | 5.0 | +0.6 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 5.6 | 6.8 | -1.3 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.1 | +0.0 |

| added | s |
|---|---|
| mork-core world::day::tests::the_sim_levels_are_the_thousandths_rounded_down | 0.0 |
| mork-core world::light::tests::sky_light_that_reaches_a_voxel_at_all_lights_it_at_the_sky_s_floor | 0.0 |
| mork-core world::mesh::tests::carried_picture::a_face_of_every_voxel_is_lit_without_a_step_where_its_squares_meet | 0.0 |
| mork-core world::mesh::tests::carried_picture::the_sky_s_floor_ramps_in_below_sky_light_1_and_is_nothing_where_none_reaches | 0.0 |
| mork-harness::bin/mork-harness profile::tests::a_column_the_harness_does_not_know_is_refused_and_so_is_one_missing_or_twice | 0.0 |
| mork-harness::bin/mork-harness profile::tests::a_failed_quits_last_frame_is_cut_short_and_no_gpu_time_arrived_in_it | 0.0 |
| mork-harness::bin/mork-harness profile::tests::a_keys_profile_passes_its_frame_under_way_over_and_no_gpu_time_arrived_in_it | 0.0 |
| mork-harness::bin/mork-harness profile::tests::a_line_that_does_not_read_as_its_kind_or_comes_out_of_its_order_fails_the_read | 0.0 |
| mork-harness::bin/mork-harness profile::tests::a_quits_profile_reads_its_last_frame_as_the_games_and_the_gpus_times_moved_back_by_the_trail | 0.0 |
| mork-harness::bin/mork-harness profile::tests::only_the_worst_frames_are_shown_in_the_order_they_came | 0.0 |
| mork-harness::bin/mork-harness profile::tests::rows_that_count_more_than_their_summary_disagree_with_it | 0.0 |
| mork-harness::bin/mork-harness profile::tests::the_frames_that_stand_out_are_found_the_quits_last_among_them_and_a_capture_passed_over | 0.0 |
| mork-harness::bin/mork-harness profile::tests::the_heaps_columns_are_the_ones_the_writer_names | 0.0 |
| mork-harness::bin/mork-harness timing::tests::a_name_the_code_holds_that_is_no_timing_fails_loudly | 0.0 |
| mork-harness::bin/mork-harness timing::tests::a_timing_line_reads_as_its_name_clock_and_summary | 0.0 |
| mork-harness::bin/mork-harness timing::tests::the_timings_known_are_the_ones_the_core_names | 0.0 |

| removed | s |
|---|---|
| mork-core world::day::tests::the_sim_level_is_the_thousandths_rounded_down | 0.0 |
| mork-harness::bin/mork-harness trial::logs::tests::the_timings_known_are_the_ones_the_core_names | 0.0 |
