### The counted suite run for review 44's range

`mise run suite-measure b712a76b` (main at review 44's range end), on the measuring host, 2026-12-12; exit 0. Its step lines, the pinned-target table and the verdict:

```
[suite-measure] $ ~/devel/mork/mise-tasks/suite-measure b712a76b
suite-measure: b712a76b4ccd1cc8273d7007355371cd0e870409 on agent1@deb19.lan
[test] $ ~/devel/mork/mise-tasks/test --measured
--- content and actor fixtures
compiled 43 content sets into /home/agent1/scratch/mork/build/110e7de7b286/content
fixtures: keeping /home/agent1/scratch/mork/build/110e7de7b286/fixtures
--- content and actor fixtures: 18 s
--- unpack assets
manifest: 699b9b98a6348017ac5c3085d7ea0cba92bb0723400e24ccedd735b895e6a020 (4553374 bytes)
skelly.bestiary: 4b0e0940543292509597c2b83fe689977fa622d6ab4bcce78cac78af3d344d6b (1210747 bytes)
skelly.body: a03bed24a2ed09379f9e3eb29822051da6c6455afcad62ae4136fb26ac9e1663 (1218376 bytes)
--- unpack assets: 1 s
--- build harness
--- build harness: 0 s
--- build rust tests
--- build rust tests: 60 s
--- build linux
   Compiling mork-core v0.0.0 (/home/agent1/devel/mork/core)
   Compiling mork-capi v0.0.0 (/home/agent1/devel/mork/capi)
   Compiling mork-server v0.0.0 (/home/agent1/devel/mork/server)
    Finished `release` profile [optimized + debuginfo] target(s) in 20.97s
built /home/agent1/scratch/mork/build/110e7de7b286/linux/client, /home/agent1/scratch/mork/build/110e7de7b286/linux/client-other-digest, /home/agent1/scratch/mork/build/110e7de7b286/linux/unit-test, /home/agent1/scratch/mork/build/110e7de7b286/linux/ui-test and /home/agent1/scratch/mork/build/110e7de7b286/linux/client-window, /home/agent1/scratch/mork/build/110e7de7b286/linux/window-close and /home/agent1/scratch/mork/build/110e7de7b286/cargo/release/mork-server
--- build linux: 29 s
--- build asan
    Finished `release` profile [optimized + debuginfo] target(s) in 0.05s
built /home/agent1/scratch/mork/build/110e7de7b286/asan/client, /home/agent1/scratch/mork/build/110e7de7b286/asan/client-other-digest, /home/agent1/scratch/mork/build/110e7de7b286/asan/unit-test, /home/agent1/scratch/mork/build/110e7de7b286/asan/ui-test and /home/agent1/scratch/mork/build/110e7de7b286/cargo/release/mork-server
--- build asan: 10 s
--- build ui analyzer
--- build ui analyzer: 0 s
other processes used 2.2 % of the machine's CPU over the 10 s under /home/agent1/scratch/mork/measure.lock before the run started, after it waited 10 s for a quiet host; a run counts with at most 7 %
--- measurement glue
--- measurement glue: 9 s
--- prune builds
--- prune builds: 0 s
--- wall check
wall-check-test: every planted read fails, and every marked read passes
--- wall check: 1 s
--- server ledger
server/tests/servers.txt lists 94 tests that start a server, 4 of them with a reason
--- server ledger: 0 s
--- rust tests
### The Rust tests' times
No run of main to hold this one against.
910 tests, 257.5 test-seconds.
The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:
| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 29.0 | 42.0 |  |  |
| mork-server::world viewer | 14.8 | 19.8 |  |  |
The phases of mork-server::world crowd:
| phase | s | main | change |
|---|---|---|---|
| join | 0.6 |  | new |
| open | 3.4 |  | new |
| hunt | 2.1 |  | new |
| join_among | 0.8 |  | new |
| build | 11.8 |  | new |
| walk | 10.0 |  | new |
| leave | 0.0 |  | new |
The phases of mork-server::world viewer:
| phase | s | main | change |
|---|---|---|---|
| join | 10.3 |  | new |
| walk | 4.2 |  | new |
| edit_drawn | 0.1 |  | new |
The 10 slowest tests, and every other over 5 s:
| test | s |
|---|---|
| mork-server::world crowd | 29.0 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 26.7 |
| mork-server::night every_client_sees_the_glowstick_wielded_and_night_hunt | 17.9 |
| mork-server::world viewer | 14.8 |
| mork-server::interest a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing | 9.2 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 9.2 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.2 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.7 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.1 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 6.6 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 6.3 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 6.0 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 5.6 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 |
--- rust tests: 68 s
--- rust doc tests
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 3 tests
...
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 1 test
.
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 4 tests
....
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
all doctests ran in 0.20s; merged doctests compilation took 0.16s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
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
scripts/client-test.sh: line 282: 1047085 Aborted                 timeout 60 $runner "$client" --content "$base" --player "$(player crash)" --crash-log "$crash_log" --crash-test "$server_addr" > /dev/null 2>&1
ok: crash log
scripts/client-test.sh: line 300: 1047091 Killed                  timeout 60 $runner "$client" --content "$base" --player "$(player killed)" --ticks 1000000 "$server_addr" > "$killed_log" 2>&1
ok: abrupt ends
ok: full server
--- client linux: 6 s
--- unit linux
unit-test: 1488 checks, 0 failed
--- unit linux: 1 s
--- ui analyze
ui-analyze: the mods check, and 4 scripts are rejected
--- ui analyze: 0 s
--- ui linux
draw heap at its floor: 1362 KiB of 2048 at most, the text 48 px
ui-test: 620 checks, 0 failed, 23 cases, 992 ms
--- ui linux: 1 s
--- window without assets
ok: window client without assets, its viewpoints culled after the session
--- window without assets: 15 s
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
said: the content cache in /home/agent1/scratch/mork/build/110e7de7b286/run/window-ui-cache-file cannot be written: /home/agent1/scratch/mork/build/110e7de7b286/run/window-ui-cache-file/content/install/972bcab19050647f.e65b718f9d7dd36f.partial-1047660-0: Not a directory (os error 20)
ok: window UI did not start on a cache folder that cannot be written, said where and why and quit with status 1
--- window ui: 30 s
--- window play
ok: the window client given --ticks 0 flew the viewpoints; the played one stayed in the world, in the player's eyes, playable after 93.720 ms, held 2 s, and ended clean at its window's close, its profile read by the harness (/home/agent1/scratch/mork/build/110e7de7b286/run/window-play-profile.txt)
--- window play: 4 s
--- client asan
ok: another digest stops the client first
ok: clean
ok: conditioned
ok: hand-past-the-kit
ok: a server of other content, fetched once
ok: changed key refused
ok: exposed key named
scripts/client-test.sh: line 282: 1048086 Aborted                 timeout 60 $runner "$client" --content "$base" --player "$(player crash)" --crash-log "$crash_log" --crash-test "$server_addr" > /dev/null 2>&1
ok: crash log
ok: abrupt ends
ok: full server
--- client asan: 7 s
--- unit asan
unit-test: 1488 checks, 0 failed
--- unit asan: 3 s
--- ui asan
draw heap at its floor: 1362 KiB of 2048 at most, the text 48 px
ui-test: 623 checks, 0 failed, 23 cases, 2248 ms
--- ui asan: 3 s
the suite took 149 s of its 151 s budget
the run held /home/agent1/scratch/mork/measure.lock exclusively
other processes used 3.0 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
suite-measure: the run of b712a76b4ccd1cc8273d7007355371cd0e870409 on agent1@deb19.lan exited 0
```
