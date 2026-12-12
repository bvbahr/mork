`scripts/suite-times.sh` as CI ran it on the roof-refetch merge f6ac250b (run 48930590087, linux, passed; "the suite took 134 s of the 151 s it is held to on the measuring host", not judged on CI; check 32 s of 60), held against main's last passing CI runs. f6ac250b's code is the range tip's: the commits after it change only .work/.

### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 910 | 910 | +0 |
| test-seconds | 234.3 | 239.7 | -5.5 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 25.8 | 42.0 | 27.9 |  |
| mork-server::world viewer | 8.7 | 19.8 | 10.6 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.5 | 0.5 | +0.0 |
| open | 2.3 | 3.1 | -0.8 |
| hunt | 2.1 | 2.1 | +0.0 |
| join_among | 0.4 | 0.5 | -0.2 |
| build | 10.4 | 11.4 | -1.0 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 5.4 | 7.0 | -1.6 |
| walk | 3.1 | 3.3 | -0.2 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 26.4 | 26.5 | -0.1 |
| mork-server::world crowd | 25.8 | 27.9 | -2.0 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 17.9 | 18.0 | -0.2 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.9 | 8.9 | +0.0 |
| mork-server::world viewer | 8.7 | 10.6 | -1.9 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.1 | 8.3 | -0.2 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.4 | 7.4 | +0.0 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.0 | 7.0 | +0.0 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 6.6 | 6.6 | +0.0 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 6.5 | 5.6 | +0.9 |
| mork-server::interest a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing | 6.0 | 8.1 | -2.1 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 5.9 | 5.9 | +0.0 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 5.4 | 6.3 | -1.0 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.1 | +0.0 |

No test added.

No test removed.
