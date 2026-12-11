`scripts/suite-times.sh` on the build host, over the junit of `mise run test` at a2e5d67d (unmeasured: "the suite took 93 s of its 151 s budget", time not judged; exit 0), 2026-12-11. Main's newest passing run gh listed was 88cc3781's (48834907118), after task/pump-live's merge, so "main" below holds the range's one new Rust test and "No test added" means none since 88cc3781; against review 40's run the range adds one (855 against 854, below). The build host was loaded by other agents' work: the two lossy-link tests read 12.7 and 8.7 s here, against 6.8 and 6.1 s in review 40's run and 6.8 and 5.7 s on main's CI, so their rise is the host's, as review 40 found of review 39's. The build host's steps: rust tests 29 s, window ui 15, window without assets 14, measurement glue 10, client linux 6, window play 5, client asan 5, the rest at most 2 each.

Tests the range changes, by hand from the diff, as suite-times compares only with 88cc3781:
- added: `mork-core` `actor_table` `a_pump_rows_every_live_actor_by_kind_in_slot_order_on_a_full_and_a_sparse_table` (task/pump-live), and `pump_cost`, `#[ignore]`, a measurement run by name, so 855 run and 8 skipped;
- extended: `mork-core` `content::view::tests`, `fog.to_sky`'s bounds (task/fog-soften); `scripts/measure-test.sh`, the refusals with no display, bundled, unbundled and deployed (task/no-display-refused); `scripts/window-ui.sh`, the devtools key steps riding the `trusted` and `forget` visits (task/review-40-fixes);
- removed: `window-ui.sh`'s own `devtools` and `devtools-denied` visits, folded into the two above.

### The Rust tests' times

Against main: its newest run for the tests' count and the tests added and removed, the median of its last 5 for times. A branch behind main shows main's newer tests as removed.

| | this run | main | change |
|---|---|---|---|
| tests | 855 | 855 | +0 |
| test-seconds | 208.9 | 212.8 | -3.9 |

The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past 1.2 × main's median, which it does not:

| test | s | target | main | |
|---|---|---|---|---|
| mork-server::world crowd | 21.1 | 42.0 | 26.0 |  |
| mork-server::world viewer | 8.4 | 19.8 | 10.6 |  |

The phases of mork-server::world crowd:

| phase | s | main | change |
|---|---|---|---|
| join | 0.5 | 0.5 | -0.1 |
| open | 1.1 | 3.0 | -2.0 |
| join_among | 0.4 | 0.5 | -0.1 |
| build | 9.0 | 11.5 | -2.6 |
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
| mork-server::world crowd | 21.1 | 26.0 | -4.9 |
| mork-server::world clients_agree_on_every_chunk_after_edits_on_a_lossy_link | 12.7 | 6.8 | +6.0 |
| mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads | 10.7 | 11.4 | -0.7 |
| mork-server::world dig::clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link | 8.7 | 5.7 | +3.0 |
| mork-server::doll a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch | 8.7 | 8.9 | -0.2 |
| mork-server::world roof::the_roof_is_known_on_a_lossy_link_by_its_digests | 8.4 | 8.3 | +0.1 |
| mork-server::world viewer | 8.4 | 10.6 | -2.2 |
| mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again | 7.5 | 7.4 | +0.1 |
| mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report | 7.1 | 7.1 | +0.0 |
| mork-server::scenarios walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall | 6.6 | 3.6 | +3.0 |
| mork-server::allocation a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads | 5.9 | 6.1 | -0.2 |
| mork-server::night night_falls_on_the_servers_clock | 5.1 | 5.2 | -0.1 |

No test added.

No test removed.
