### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 824 | 824 | +0 |
| test-seconds | 204.3 | 219.0 | -14.7 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 21.5 | 42.0 | 26.6 |  |
| mork-server::world viewer | 9.4 | 19.8 | 11.8 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.5 | 0.5 | +0.0 |
| open | 1.1 | 3.3 | -2.2 |
| join_among | 0.5 | 0.6 | -0.1 |
| build | 9.2 | 12.0 | -2.8 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 5.9 | 7.9 | -2.0 |
| walk | 3.3 | 3.7 | -0.4 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 21.5 | 26.6 | -5.1 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 10.9 | 11.4 | -0.4 |
| mork-server::world viewer | 9.4 | 11.8 | -2.5 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.8 | 9.1 | -0.3 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.2 | 8.4 | -0.2 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 7.9 | 5.6 | +2.3 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 7.7 | 5.6 | +2.1 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.5 | 7.5 | +0.1 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.1 | 7.0 | +0.0 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 5.9 | 6.0 | -0.1 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.2 | -0.1 |

No test added.

No test removed.
