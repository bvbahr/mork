---
created: 2026-12-04
needs: owner
---

# B-LCRKFUSRH743OFQ5 World tests' wall-time bounds hold only on an unloaded host and the optimised profile

## Why
Some world-test bounds measure the host rather than the code. Several hold in a debug build only because mork-core and mork-server are optimised in dev (D-RST3TMLDWCF77PJZ), and several fail under load the test does not own; a bound coupled to the profile breaks silently when the profile changes, and one that fails under outside load teaches people to rerun and can block a merge.

## Notes
Merged from B-YTLFD7BIR44M42EC and task/suite-stamp's Harvest line on the loaded rob1 run.
- server/tests/world.rs: the tick bounds of the multi-client tests (several clients meshing beside the server; one edit queues 27 mesh jobs) and an_edit_costs_the_tick_no_more_than_its_share_of_the_budget hold in debug only with the optimised packages.
- a_join_among_seven_idle_players_misses_no_tick gave up at STEP_LIMIT (server/tests/support/mod.rs) under a host load of 17 (slice/content's merge, debug) and again at load 11 on rob1 (suite-stamp's first measured run), where the roof test also read missed_ticks 1; both passed alone. Their wall-time asserts measure the scheduler (L-2F3F3OPZ7SQ2PKS6, L-EDBQ3FABVUVCSD5K): the eight in-process clients' meshing starved of CPU is the first suspect.
Bound each test by what it owns, or move its bound to the release run on the reference machine as the edit-drawn frame bound was (green-ci, 2026-12-07). Owner, overarching-2 sheet (tick-clock = cpu): the tick budget reads the sim thread's CPU time, wall time beside it as the host's health (done: `busy_cpu`, D-CBCY4M2MH23FPM7A), so a tick bound read as CPU time stops measuring the scheduler; the missed-tick and STEP_LIMIT bounds, which are wall time by nature, still need this item.
- 2026-12-08, review 3's rob1 run (exclusive lock, others' load 15 from another session's vitest): a_tick_full_of_edits_to_fresh_chunks_holds_the_budget (p99 43 ms) and a_join_among_seven_idle_players_misses_no_tick failed, so the run exited as failed (100), not void (3): a test bound broken by outside load ends the run before the stamp can judge it void. Either the load verdict comes first, or these bounds leave the suite.
- The judgement half, that a measured run judge its load when its tests fail too (overarching review 3, R3-D4, as B-W5FFOKWP2UZURTDG), was done in task/suite-stamp: a failure under outside load is now void, not failed (D-4DCUEZRCVRYPM5K4).
- task/tick-cpu (merged 2b8620b): the tick-percentile half is done, the budget is judged on the sim thread's CPU time; the missed-tick and STEP_LIMIT bounds and the other wall-time bounds remain.
- 2026-12-08, task/tick-waits (owner, tick-wait-bound = judge-overruns): the tick-budget helper (server/tests/support/mod.rs#assert_tick_budget) now holds `load_overruns` to zero for all ten of its callers, and `missed_ticks` for server/tests/scenarios/link.rs too, which held it before only in world.rs. Both join this item's wall-time bounds: a load's deadline runs on generation threads that share the cores with the scenario's own clients.
- Overarching review 5: rename the two join tests (eight_players_opening_their_view_distances_at_once_keep_the_tick_rate, a_join_among_seven_idle_players_misses_no_tick) for what they hold, the tick budget too, when their bounds are settled.
- 2026-12-10, deb15 (8 cores, two other sessions sharing it, load 11 to 34): the load_overruns, skipped-tick and view-opening assertions fail 3 to 7 a full suite while coders run theirs, and pass alone (task/hud-look, task/action, task/locomotion); every coder reruns them by hand. Main with task/action merged (load about 7): a_join_among_seven_idle_players_misses_no_tick aborted with 'the view distance did not open' after 22.8 s in the suite, and passed alone 3 of 3 in 9.4 s. Folded from B-NCJNIN7BS6XSXR2M (overarching review 26).
- 2026-12-10: the owner's call asked on drive-calls/2026-12-10-world-bounds (dert shelf): judge the wall-clock bounds only on a measured run, give headroom, or move the tests out of the suite.
- From task/ci-margin: the join among seven idle players and the view distance walked spread 10-20 s each on CI's runner; their spread, not the suite's mean, now decides where the non-drawn steps land.
- 2026-12-10: a_join_among_seven_idle_players_misses_no_tick aborted on CI's linux runner (run 48534583008, task/prune-keyless, a scripts-only change), the first CI flake of it seen since ci-margin; rerun.
- 2026-12-10: again on main's CI (run 48538913471 at 7622c6e0, linux; SIGABRT at 25.3 s, the test's guard): two aborts in the last three CI runs that ran it; rerun. The world-bounds call would end the reruns.
