`scripts/suite-times.sh` on the build host, over the junit of `mise run test` at 4248e14e (unmeasured: "the suite took 105 s of its 151 s budget", time not judged; exit 0), 2026-12-11. Main's newest passing run gh listed was 1b5fd1c1's (48813087943), the range's start, so "main" below is where the range began and "added" is the range's whole growth in Rust tests. The build host's steps: rust tests 30 s, window ui 28, window without assets 14, measurement glue 7, client linux 6, client asan 6, window play 4, unit asan 2, ui asan 2, the rest at most 2 each.

### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 854 | 849 | +5 |
| test-seconds | 198.6 | 205.5 | -6.9 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 21.1 | 42.0 | 25.8 |  |
| mork-server::world viewer | 8.3 | 19.8 | 10.6 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.5 | 0.5 | +0.0 |
| open | 1.0 | 3.0 | -2.0 |
| join_among | 0.4 | 0.5 | -0.1 |
| build | 9.0 | 11.3 | -2.4 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 5.1 | 6.9 | -1.8 |
| walk | 3.1 | 3.4 | -0.3 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 21.1 | 25.8 | -4.7 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 10.7 | 11.3 | -0.6 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.7 | 8.9 | -0.2 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.4 | 8.3 | +0.1 |
| mork-server::world viewer | 8.3 | 10.6 | -2.3 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.6 | 7.4 | +0.2 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.1 | 7.1 | +0.0 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 6.8 | 6.8 | +0.0 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 6.6 | 3.6 | +3.0 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 6.1 | 5.6 | +0.4 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 5.9 | 6.1 | -0.2 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.2 | -0.1 |

| added | s |
|---|---|
| mork-core content::client::tests::the_devtools_are_a_bounded_list_of_tools_each_named_once_in_words_a_player_reads | 0.0 |
| mork-core content::client::tests::the_devtools_key_is_a_key_no_other_control_has | 0.0 |
| mork-core pages::tests::a_mesh_of_no_pages_holds_no_sector | 0.0 |
| mork-core pages::tests::the_live_pages_stay_grouped_by_sector_through_churn | 0.0 |
| mork-core pages::tests::the_sectors_fill_to_the_chunks_held_and_empty_again | 0.0 |

No test removed.
