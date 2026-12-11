### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 830 | 824 | +6 |
| test-seconds | 207.6 | 219.0 | -11.4 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 22.1 | 42.0 | 26.6 |  |
| mork-server::world viewer | 9.6 | 19.8 | 11.8 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.6 | 0.5 | +0.1 |
| open | 1.4 | 3.3 | -2.0 |
| join_among | 0.5 | 0.6 | -0.1 |
| build | 9.4 | 12.0 | -2.6 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 5.7 | 7.9 | -2.2 |
| walk | 3.7 | 3.7 | +0.0 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 22.1 | 26.6 | -4.6 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 10.8 | 11.4 | -0.5 |
| mork-server::world viewer | 9.6 | 11.8 | -2.3 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.9 | 9.1 | -0.2 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.8 | 8.4 | +0.4 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.7 | 7.5 | +0.2 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.1 | 7.0 | +0.0 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 6.0 | 6.0 | +0.0 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 5.5 | 5.6 | -0.2 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 5.3 | 5.6 | -0.3 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.2 | -0.1 |

| added | s |
|---|---|
| mork-harness::bin/mork-harness trial::logs::tests::a_window_says_the_view_was_not_whole_only_where_nothing_else_is_against_it | 0.0 |
| mork-harness::bin/mork-harness trial::rung::tests::a_void_view_rung_is_read_as_the_view_only_where_its_window_and_gate_say_so | 0.0 |
| mork-harness::bin/mork-harness trial::walk::tests::a_cap_at_the_lower_boundary_rung_in_confirm_leaves_the_limit_unsettled | 0.0 |
| mork-harness::bin/mork-harness trial::walk::tests::a_view_not_kept_whole_among_the_confirm_runs_caps_only_as_the_third_in_a_row | 0.0 |
| mork-harness::bin/mork-harness trial::walk::tests::each_state_has_its_word | 0.0 |
| mork-harness::bin/mork-harness trial::walk::tests::the_third_view_not_kept_whole_in_a_row_caps_the_trial_there | 0.0 |
| mork-harness::bin/mork-harness verdict::tests::a_view_not_whole_is_the_view_cap_only_where_the_gate_finds_nothing_else | 0.0 |

| removed | s |
|---|---|
| mork-harness::bin/mork-harness verdict::tests::an_unopened_window_is_the_join_cap_only_where_the_gate_finds_nothing_else | 0.0 |
