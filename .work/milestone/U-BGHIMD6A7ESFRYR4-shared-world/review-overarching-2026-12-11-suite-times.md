### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 811 | 795 | +16 |
| test-seconds | 194.0 | 218.6 | -24.7 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 21.1 | 42.0 | 28.1 |  |
| mork-server::world viewer | 8.3 | 19.8 | 13.2 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.5 | 0.5 | +0.0 |
| open | 1.0 | 3.9 | -2.9 |
| join_among | 0.4 | 0.6 | -0.2 |
| build | 9.0 | 12.9 | -3.9 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 5.0 | 9.0 | -4.0 |
| walk | 3.1 | 4.0 | -1.0 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 21.1 | 28.1 | -7.1 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 10.9 | 11.5 | -0.6 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 9.0 | 8.2 | +0.8 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.7 | 8.9 | -0.1 |
| mork-server::world viewer | 8.3 | 13.2 | -4.9 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.6 | 7.5 | +0.1 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.3 | 7.1 | +0.2 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 6.4 | 5.5 | +0.8 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 6.1 | 6.0 | +0.1 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 5.9 | 6.0 | -0.1 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.2 | -0.1 |

| added | s |
|---|---|
| mork-harness::bin/mork-harness scenarios::store::tests::a_breach_compared_before_any_anchor_is_confirmed_once_one_is_pinned | 0.0 |
| mork-harness::bin/mork-harness scenarios::store::tests::a_confirmation_that_comes_back_void_or_broken_holds_the_store_for_a_look | 0.0 |
| mork-harness::bin/mork-harness scenarios::store::tests::a_count_that_is_none_when_healthy_is_flagged_only_past_an_allowance_and_a_span_timed_once_never | 0.0 |
| mork-harness::bin/mork-harness scenarios::store::tests::a_flagged_run_is_confirmed_against_the_references_it_was_compared_with | 0.1 |
| mork-harness::bin/mork-harness scenarios::store::tests::a_moment_reads_as_its_utc_day | 0.0 |
| mork-harness::bin/mork-harness scenarios::store::tests::a_run_is_recorded_once_with_its_verdict_logs_and_kind | 0.0 |
| mork-harness::bin/mork-harness scenarios::store::tests::records_and_documents_alone_move_no_measurement | 0.0 |
| mork-harness::bin/mork-harness scenarios::store::tests::the_day_is_skipped_only_when_every_cursor_is_covered_and_nothing_is_owed | 0.0 |
| mork-harness::bin/mork-harness scenarios::tests::a_figure_a_budget_holds_that_the_run_does_not_give_breaks_the_instrument | 0.0 |
| mork-harness::bin/mork-harness scenarios::tests::a_figure_line_reads_as_its_name_value_and_unit | 0.0 |
| mork-harness::bin/mork-harness scenarios::tests::a_run_holds_within_every_budget_and_breaks_on_any_figure_over_one | 0.0 |
| mork-harness::bin/mork-harness scenarios::tests::a_run_is_judged_only_when_every_part_s_stamp_holds | 0.0 |
| mork-harness::bin/mork-harness scenarios::tests::a_scenario_whose_checks_failed_or_whose_phase_gives_no_figure_breaks_the_instrument | 0.0 |
| mork-harness::bin/mork-harness scenarios::tests::the_report_says_each_budget_s_worst_figure_and_what_it_took | 0.0 |
| mork-harness::bin/mork-harness trial::plan::tests::a_budget_holds_a_figure_by_its_name_or_the_end_of_it_after_a_dot | 0.0 |
| mork-harness::bin/mork-harness trial::plan::tests::the_scenarios_parts_are_judged_by_budgets_that_read_what_each_gives | 0.0 |

No test removed.
