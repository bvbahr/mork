### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 813 | 812 | +1 |
| test-seconds | 236.7 | 217.3 | +19.4 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 23.4 | 42.0 | 28.2 |  |
| mork-server::world viewer | 10.8 | 19.8 | 13.2 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.6 | 0.5 | +0.1 |
| open | 1.9 | 3.9 | -2.0 |
| join_among | 0.6 | 0.6 | -0.1 |
| build | 10.0 | 12.9 | -2.8 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 7.1 | 8.9 | -1.8 |
| walk | 3.5 | 4.0 | -0.5 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 23.4 | 28.2 | -4.8 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 11.2 | 11.3 | -0.1 |
| mork-server::world viewer | 10.8 | 13.2 | -2.4 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.9 | 9.0 | -0.1 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.6 | 8.3 | +0.2 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 8.3 | 5.7 | +2.6 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 8.1 | 7.5 | +0.6 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 8.0 | 5.8 | +2.2 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.2 | 7.1 | +0.1 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 6.0 | 6.0 | +0.0 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.3 | -0.1 |

| added | s |
|---|---|
| mork-harness::bin/mork-harness trial::logs::tests::memory_is_read_from_the_end_of_a_visit_measured_or_not | 0.0 |

No test removed.
