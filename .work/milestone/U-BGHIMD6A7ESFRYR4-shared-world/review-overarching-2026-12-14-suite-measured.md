### The counted suite run for review 46's range

`mise run suite-measure 9150e86b` (main at review 46's range end), on the measuring host, 2026-12-14; exit 0. Its step lines, tables and verdict:

```
--- content and actor fixtures
compiled 50 content sets into <scratch>/build/110e7de7b286/content
manifest: 699b9b98a6348017ac5c3085d7ea0cba92bb0723400e24ccedd735b895e6a020 (4553374 bytes)
skelly.bestiary: 4b0e0940543292509597c2b83fe689977fa622d6ab4bcce78cac78af3d344d6b (1210747 bytes)
skelly.body: a03bed24a2ed09379f9e3eb29822051da6c6455afcad62ae4136fb26ac9e1663 (1218376 bytes)
mob cache: 0 mob(s) reused, 3 baked
fixtures: 183 low-level, 300 orchestrated, 9 doll; skelly posedActor agrees within 8.881784197001252e-16
--- content and actor fixtures: 25 s
--- unpack assets
manifest: 699b9b98a6348017ac5c3085d7ea0cba92bb0723400e24ccedd735b895e6a020 (4553374 bytes)
skelly.bestiary: 4b0e0940543292509597c2b83fe689977fa622d6ab4bcce78cac78af3d344d6b (1210747 bytes)
skelly.body: a03bed24a2ed09379f9e3eb29822051da6c6455afcad62ae4136fb26ac9e1663 (1218376 bytes)
--- unpack assets: 1 s
--- build harness
--- build harness: 0 s
--- build rust tests
--- build rust tests: 95 s
--- build linux
built <scratch>/build/110e7de7b286/linux/client, <scratch>/build/110e7de7b286/linux/client-other-digest, <scratch>/build/110e7de7b286/linux/unit-test, <scratch>/build/110e7de7b286/linux/ui-test and <scratch>/build/110e7de7b286/linux/client-window, <scratch>/build/110e7de7b286/linux/window-close and <scratch>/build/110e7de7b286/cargo/release/mork-server
--- build linux: 32 s
--- build asan
built <scratch>/build/110e7de7b286/asan/client, <scratch>/build/110e7de7b286/asan/client-other-digest, <scratch>/build/110e7de7b286/asan/unit-test, <scratch>/build/110e7de7b286/asan/ui-test and <scratch>/build/110e7de7b286/cargo/release/mork-server
--- build asan: 10 s
--- build ui analyzer
--- build ui analyzer: 0 s
other processes used 3.1 % of the machine's CPU over the 10 s under <scratch>/measure.lock before the run started, after it waited 10 s for a quiet host; a run counts with at most 7 %
--- measurement glue
--- measurement glue: 10 s
--- prune builds
--- prune builds: 1 s
--- wall check
wall-check-test: every planted read fails, and every marked read passes
--- wall check: 1 s
--- server ledger
server/tests/servers.txt lists 97 tests that start a server, 7 of them with a reason
--- server ledger: 0 s
--- rust tests

No run of main to hold this one against.

1107 tests, 301.1 test-seconds.

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 36.9 | 42.0 |  |  |
| mork-server::world viewer | 14.4 | 19.8 |  |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.7 |  | new |
| open | 3.6 |  | new |
| join_among | 0.8 |  | new |
| build | 12.9 |  | new |
| walk | 10.0 |  | new |
| leave | 0.0 |  | new |
| hunt | 2.2 |  | new |

The phases of mork-server::world viewer:

| phase | s | main | change |
|---|---|---|---|
| join | 10.0 |  | new |
| walk | 4.2 |  | new |
| edit_drawn | 0.1 |  | new |

The 10 slowest tests, and every other over 5 s:

| test | s |
|---|---|
| mork-server::world crowd | 36.9 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 18.8 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 18.2 |
| mork-server::world viewer | 14.4 |
| mork-server::scenarios walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says | 13.3 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 11.4 |
| mork-server::interest a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing | 9.3 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 9.2 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.6 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 8.5 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.7 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 6.2 |
| mork-server::night night_falls_on_the_servers_clock | 5.4 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 5.3 |
--- rust tests: 64 s
--- rust doc tests

running 0 tests



running 0 tests



running 0 tests



running 4 tests


running 0 tests



running 0 tests



running 1 test


running 4 tests

all doctests ran in 0.20s; merged doctests compilation took 0.16s

running 0 tests


--- rust doc tests: 1 s
--- client linux
ok: another digest stops the client first
ok: a stale join is not a join
ok: clean
ok: conditioned
ok: hand-past-the-kit
ok: a server of other content, fetched once
ok: changed key refused
ok: exposed key named
scripts/client-test.sh: line 283: 1472024 Aborted                 timeout 60 $runner "$client" --content "$base" --player "$(player crash)" --crash-log "$crash_log" --crash-test "$server_addr" > /dev/null 2>&1
ok: crash log
ok: abrupt ends
ok: full server
--- client linux: 7 s
--- unit linux
unit-test: 1564 checks, 0 failed
--- unit linux: 1 s
--- ui analyze
ui-analyze: the mods check, and 10 scripts are rejected
--- ui analyze: 0 s
--- ui linux
draw heap at its floor: 1362 KiB of 2048 at most, the text 48 px
ui-test: 628 checks, 0 failed, 23 cases, 1000 ms
--- ui linux: 1 s
--- window without assets
ok: window client without assets, its viewpoints culled after the session
--- window without assets: 14 s
--- window ui
ok: window UI declined, retried and quit
ok: window UI asked to trust, left, was asked again and trusted
ok: window UI's devtools panel opened, switched flight on and off and closed, by the keyboard alone
ok: window UI refused a changed key
ok: window UI named the file when a key could not be forgotten
ok: window UI forgot a changed key, was asked afresh and trusted
ok: window UI's devtools panel said flight is not granted, kept it off and closed on Escape
ok: window UI named a damaged known servers file
ok: window UI did not start on a key others may read, said why and quit with status 1
said: the content cache in <scratch>/build/110e7de7b286/run/window-ui-cache-file cannot be written: <scratch>/build/110e7de7b286/run/window-ui-cache-file/content/install/28800d06b65b10d9.7913219862fd4ebb.partial-1472659-0: Not a directory (os error 20)
ok: window UI did not start on a cache folder that cannot be written, said where and why and quit with status 1
--- window ui: 31 s
--- window play
ok: the window client given --ticks 0 flew the viewpoints; the played one stayed in the world, in the player's eyes, playable after 104.301 ms, held 2 s, and ended clean at its window's close, its profile read by the harness (<scratch>/build/110e7de7b286/run/window-play-profile.txt)
--- window play: 4 s
--- client asan
ok: another digest stops the client first
ok: clean
ok: conditioned
ok: hand-past-the-kit
ok: a server of other content, fetched once
ok: changed key refused
ok: exposed key named
scripts/client-test.sh: line 283: 1473105 Aborted                 timeout 60 $runner "$client" --content "$base" --player "$(player crash)" --crash-log "$crash_log" --crash-test "$server_addr" > /dev/null 2>&1
ok: crash log
ok: abrupt ends
ok: full server
--- client asan: 7 s
--- unit asan
unit-test: 1564 checks, 0 failed
--- unit asan: 3 s
--- ui asan
draw heap at its floor: 1362 KiB of 2048 at most, the text 48 px
ui-test: 631 checks, 0 failed, 23 cases, 2262 ms
--- ui asan: 2 s
the suite took 147 s of its 151 s budget
the run held <scratch>/measure.lock exclusively
other processes used 2.6 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
```
