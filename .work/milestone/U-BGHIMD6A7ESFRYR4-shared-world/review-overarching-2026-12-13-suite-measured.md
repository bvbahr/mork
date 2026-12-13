### The counted suite run for review 45's range

`mise run suite-measure d1cd4de2` (main at review 45's range end), on the measuring host, 2026-12-13; exit 0. Its step lines, tables and verdict:

```
--- content and actor fixtures
--- content and actor fixtures: 1 s
--- unpack assets
--- unpack assets: 0 s
--- build harness
--- build harness: 0 s
--- build rust tests
--- build rust tests: 1 s
--- build linux
--- build linux: 26 s
--- build asan
--- build asan: 10 s
--- build ui analyzer
--- build ui analyzer: 1 s
other processes used 2.6 % of the machine's CPU over the 10 s under /home/agent1/scratch/mork/measure.lock before the run started, after it waited 10 s for a quiet host; a run counts with at most 7 %
--- measurement glue
--- measurement glue: 10 s
--- prune builds
--- prune builds: 1 s
--- wall check
--- wall check: 0 s
--- server ledger
--- server ledger: 0 s
--- rust tests
The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:
| test | s | target | main | |
| mork-server::world crowd | 38.0 | 42.0 |  |  |
| mork-server::world viewer | 15.8 | 19.8 |  |  |
The phases of mork-server::world crowd:
| phase | s | main | change |
| join | 0.7 |  | new |
| open | 3.9 |  | new |
| join_among | 0.9 |  | new |
| build | 13.4 |  | new |
| walk | 10.0 |  | new |
| leave | 0.0 |  | new |
| hunt | 2.2 |  | new |
The phases of mork-server::world viewer:
| phase | s | main | change |
| join | 11.1 |  | new |
| walk | 4.5 |  | new |
| edit_drawn | 0.1 |  | new |
The 10 slowest tests, and every other over 5 s:
| test | s |
| mork-server::world crowd | 38.0 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 18.9 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 18.4 |
| mork-server::world viewer | 15.8 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 11.8 |
| mork-server::scenarios walk::a_player_predicted_over_each_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 11.2 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.9 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.6 |
| mork-server::interest a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing | 8.1 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.6 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 7.1 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 6.2 |
| mork-server::night night_falls_on_the_servers_clock | 5.2 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 5.1 |
--- rust tests: 66 s
--- rust doc tests
--- rust doc tests: 2 s
--- client linux
--- client linux: 6 s
--- unit linux
--- unit linux: 1 s
--- ui analyze
--- ui analyze: 0 s
--- ui linux
--- ui linux: 1 s
--- window without assets
--- window without assets: 15 s
--- window ui
--- window ui: 30 s
--- window play
--- window play: 5 s
--- client asan
--- client asan: 6 s
--- unit asan
--- unit asan: 3 s
--- ui asan
--- ui asan: 3 s
the suite took 149 s of its 151 s budget
the run held /home/agent1/scratch/mork/measure.lock exclusively
other processes used 2.4 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
suite-measure: the run of d1cd4de2e284c3ea9f05674e31bc02eb75ceb4d2 on agent1@deb19.lan exited 0
```
