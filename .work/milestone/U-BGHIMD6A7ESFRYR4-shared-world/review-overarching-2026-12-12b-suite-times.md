`scripts/suite-times.sh` as CI ran it on the join-split merge ac8e500d (run 48924876647, linux, passed; "the suite took 153 s of the 151 s it is held to on the measuring host", not judged on CI; check 58 s of 60), held against main's last passing CI runs. ac8e500d's code is the range tip's: the commits after it change only .work/.

### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 909 | 907 | +2 |
| test-seconds | 265.2 | 205.5 | +59.7 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 30.6 | 42.0 | 26.1 |  |
| mork-server::world viewer | 13.6 | 19.8 | 10.6 | over main's median |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.6 | 0.5 | +0.1 |
| open | 4.0 | 3.1 | +0.9 |
| hunt | 2.1 | 2.1 | +0.0 |
| join_among | 0.9 | 0.6 | +0.3 |
| build | 12.8 | 11.5 | +1.3 |
| walk | 10.0 | 10.0 | +0.0 |
| leave | 0.0 | 0.0 | +0.0 |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 9.4 | 6.8 | +2.6 |
| walk | 3.9 | 3.6 | +0.3 |
| edit_drawn | 0.1 | 0.1 | +0.0 |

The 10 slowest tests, and every other over 5 s:

| test | s | main | change |
|---|---|---|---|
| mork-server::world crowd | 30.6 | 26.1 | +4.5 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 26.8 | 11.4 | +15.4 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 18.3 | 18.2 | +0.1 |
| mork-server::world viewer | 13.6 | 10.6 | +3.0 |
| mork-server::interest a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing | 10.9 | 7.4 | +3.5 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.9 | 8.9 | +0.0 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.4 | 8.5 | -0.1 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.4 | 7.4 | +0.0 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.0 | 7.0 | +0.0 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 6.6 | 6.6 | +0.0 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 6.6 | 5.6 | +1.0 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 6.0 | 6.0 | +0.0 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 5.2 | 5.8 | -0.6 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.2 | +0.0 |

| added | s |
|---|---|
| mork-server::world the_join_ends_at_held_though_the_near_part_is_not_meshed | 0.0 |
| mork-server::world the_join_reports_the_near_part_meshed_before_held_as_its_step | 0.0 |

No test removed.
