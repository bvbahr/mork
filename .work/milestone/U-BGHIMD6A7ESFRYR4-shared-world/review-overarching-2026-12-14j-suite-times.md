### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 1237 | 1224 | +13 |
| test-seconds | 233.6 | 292.4 | -58.8 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 25.2 | 42.0 | 31.9 |  |
| mork-server::world viewer | 10.0 | 19.8 | 11.1 |  |
| mork-server::scenarios walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 20.7 | 30.0 | 20.0 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.6 | 0.6 | -0.1 |
| open | 0.9 | 3.5 | -2.6 |
| join_among | 0.5 | 0.9 | -0.4 |
| build | 9.0 | 12.6 | -3.6 |
| hunt | 2.2 | 2.2 | +0.0 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 6.7 | 7.7 | -1.0 |
| walk | 3.1 | 3.4 | -0.3 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 25.2 | 31.9 | -6.8 |
| mork-server::scenarios walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 20.7 | 20.0 | +0.7 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 20.2 | 21.2 | -1.0 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 19.2 | 19.8 | -0.6 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 12.9 | 13.0 | -0.1 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 10.7 | 11.8 | -1.1 |
| mork-server::world viewer | 10.0 | 11.1 | -1.1 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.4 | 9.0 | -0.6 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 8.1 | 10.4 | -2.3 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.5 | 7.9 | -0.4 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 6.7 | 7.8 | -1.1 |

| added | s |
|---|---|
| mork-harness report::tests::malformed_known_report_lines_are_rejected | 0.0 |
| mork-harness report::tests::parses_frozen_memory_untimed_shots_display_checks_and_builds | 0.0 |
| mork-harness report::tests::window_void_reasons_match_each_condition | 0.0 |
| mork-harness timing::tests::a_name_the_code_holds_that_is_no_timing_fails_loudly | 0.0 |
| mork-harness timing::tests::a_timing_line_reads_as_its_name_clock_and_summary | 0.0 |
| mork-harness timing::tests::the_timings_known_are_the_ones_the_core_names | 0.0 |
| mork-harness::bin/mork-harness frames::tests::frame_judge_enforces_memory_at_exit_and_held_shots | 0.0 |
| mork-harness::bin/mork-harness frames::tests::frame_judge_leaves_evidence_unjudged_and_enforces_software_renderer_rules | 0.0 |
| mork-harness::bin/mork-harness frames::tests::frame_judge_voids_measurements_before_client_or_gate_failures | 0.0 |
| mork-harness::bin/mork-harness frames::tests::light_check_requires_every_viewpoint_judged_and_each_needed_kind_present | 0.0 |
| mork-harness::bin/mork-harness frames::tests::on_work_list_overrides_default_requirements | 0.0 |
| mork-harness::bin/mork-harness frames::tests::synced_gate_and_gpu_count_bounds_reject_violations | 0.0 |
| mork-harness::bin/mork-harness frames::tests::ticks_mode_requires_work_timings_including_worker_job_and_beam_exposure | 0.0 |
| mork-harness::bin/mork-harness frames::tests::unsynced_gates_allow_presenting_cost_and_catch_limiters_and_vsync | 0.0 |
| mork-harness::bin/mork-harness run::window_ui::tests::cache_unusable_line_matcher_requires_folder_and_os_error | 0.0 |
| mork-harness::bin/mork-harness run::window_ui::tests::guards_derive_every_client_and_server_deadline_with_one_margin | 0.0 |

| removed | s |
|---|---|
| mork-harness::bin/mork-harness timing::tests::a_name_the_code_holds_that_is_no_timing_fails_loudly | 0.0 |
| mork-harness::bin/mork-harness timing::tests::a_timing_line_reads_as_its_name_clock_and_summary | 0.0 |
| mork-harness::bin/mork-harness timing::tests::the_timings_known_are_the_ones_the_core_names | 0.0 |
