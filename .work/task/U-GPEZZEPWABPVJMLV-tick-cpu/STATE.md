---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - ServerStats publishes per-tick sim-thread CPU time beside wall time, on linux and windows
  - Every test and judgement that reads the tick budget reads CPU time; wall time is reported, not judged
  - D-CBCY4M2MH23FPM7A's refs point at the code that carries it; CI green on linux and windows
---

# task/tick-cpu

## Purpose
The 8 ms tick budget reads the sim thread's CPU time, with wall time beside it as the host's health (owner, tick-clock = cpu).

## Scope
In: one reading of the calling thread's CPU clock for linux and windows (core/src/thread_cpu.rs#used: clock_gettime(CLOCK_THREAD_CPUTIME_ID), GetThreadTimes, the clocks the C client's thread_cpu_ns reads); ServerStats' tick work split into `busy_cpu` and `busy_wall`, each printed line naming its clock; every tick-budget assert in server/tests moved to `busy_cpu` through one helper (server/tests/support/mod.rs#assert_tick_budget), the two join tests that only reported the tick now held to it; D-CBCY4M2MH23FPM7A's refs and D-NBONQOCRU2UWE2FN's Consequences, at the lead's direction.
Out: the missed-tick and STEP_LIMIT bounds, wall time by nature (B-LCRKFUSRH743OFQ5); re-measuring the desk cap on a quiet rob1 (B-5MJ655G37MPYXPNP); other records, which the lead edits on main (AGENTS.md).

## Context & constraints
mork-server forbids unsafe, so the clock lives in the core, the crate's unsafe boundary. /proc/thread-self/schedstat was not taken: a file read on the sim thread each tick, and linux only. Windows' thread CPU moves only at each scheduler tick (D-NBONQOCRU2UWE2FN), so its line is labelled as the client labels it, and budgets are judged on rob1's linux. CI is GitHub Actions only (no local builds); its windows job cross-builds.

### Origin
Promoted from backlog: B-7ITDDRXCNE5WEZ4V (perf) Record the server's tick busy as thread CPU time beside wall time

### Why
The tick's busy time is wall time, which on a loaded host or beside in-process test clients is mostly the scheduler's (L-2F3F3OPZ7SQ2PKS6); the 8 ms budget cannot tell the sim's own work from waiting for a CPU.

### Notes
perf. Read the sim thread's CPU time (/proc/thread-self/schedstat or the thread CPU clock) per tick and publish it beside the wall time in server/src/stats.rs#ServerStats. Owner, overarching-2 sheet (tick-clock = cpu): the 8 ms tick budget reads the sim thread's CPU time, and wall time is published beside it as the host's health (D-CBCY4M2MH23FPM7A). The tests and judgements that read the tick's busy time move to the CPU time with it (B-LCRKFUSRH743OFQ5, B-5MJ655G37MPYXPNP).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Review, then finalize: the lead carries the Harvest into the records on main.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- CI run 48160730175 on 9a503b0, after the review fixes (https://github.com/roobie/mork/actions/runs/48160730175): linux (check, test: 426 of 426 Rust tests passed, every scripted step ok) and windows (cross-build) green.
- CI run 48156640910 on 5154211 (https://github.com/roobie/mork/actions/runs/48156640910): linux (check, test: 426 of 426 Rust tests passed, every scripted step ok) and windows (cross-build) green. The first run, 48155763412 on 9470756, failed clippy on an unchecked `Duration` subtraction in thread_cpu's test, fixed in 5154211.
- Publishes CPU beside wall, linux and windows: core/src/thread_cpu.rs#used reads clock_gettime(CLOCK_THREAD_CPUTIME_ID) off windows and GetThreadTimes on windows, labelled by `thread_cpu::CLOCK` ("thread cpu", or "thread cpu, per scheduler tick" on windows, as the client labels it); server/src/sim.rs#run reads it around run_tick; server/src/stats.rs#ServerStats has `busy_cpu` and `busy_wall`, printed as `tick busy [thread cpu]` and `tick busy [wall]`, with `tick lateness [wall]` and `generation work [wall]` naming their clocks too. The windows reading is proven by the cross-build only: CI runs no windows tests. thread_cpu's unit test (core) shows a sleep uses next to no CPU and a spin uses some. The helper asserts `busy_cpu` counted every tick, so a CPU clock that went unread fails it (D-NBONQOCRU2UWE2FN); link.rs also asserts `busy_wall` counted every tick. A reading that runs back counts as unread (`checked_sub`), as the C client's does.
- Every judgement reads CPU: server/tests/support/mod.rs#assert_tick_budget is the one tick-budget assert, on `busy_cpu` against `tick_p99_limit` (the period in debug, 8 ms in release). It has ten call sites: the seven in world.rs that asserted the wall p99 (Scenario::finish, roof::scenario and dig::scenario, each shared by several tests, and a_tick_full_of_edits_to_fresh_chunks_holds_the_budget, eight_walking_players_hold_the_tick_budget_and_the_steady_rate, the_client_view_distance_walked_in_a_straight_line_holds_the_budgets, eight_players_building_at_every_tick_hold_the_tick_budget), the two world.rs tests that only reported it (eight_players_opening_their_view_distances_at_once_keep_the_tick_rate, a_join_among_seven_idle_players_misses_no_tick), whose reason not to assert was the wall clock, and link.rs, which held the p99 to the period by hand. an_edit_costs_the_tick_no_more_than_its_share_of_the_budget takes its idle mean and per-edit cost from `busy_cpu`, and its share from `tick_p99_limit`. Wall time is printed beside each (support's `tick_busy`), judged nowhere. No script or mise task judged the tick's busy time (scripts/bench.sh, frames.sh and dig.sh print the server's counters; rg found no reader of "tick busy"), so none moved.
- D-CBCY4M2MH23FPM7A's refs now name core/src/thread_cpu.rs#used, server/src/stats.rs#ServerStats and server/tests/support/mod.rs#assert_tick_budget (edited on this branch at the lead's direction).
- S2, rob1 release run of the two join tests on main 2b8620b (2026-12-08 22:40, exclusive lock, governor powersave, load 1.5): both pass in 14.7 s. eight_players_opening_their_view_distances_at_once_keep_the_tick_rate: tick busy [thread cpu] p99 1.17 ms, max 1.17 ms over 61 ticks, against [wall] p99 5.9 ms; a_join_among_seven_idle_players_misses_no_tick: [thread cpu] p99 1.36 ms, max 1.68 ms over 244 ticks, [wall] p99 1.36 ms. The joins' wall p99 is five times their CPU p99, the scheduler's wait L-2F3F3OPZ7SQ2PKS6 names; both hold the 8 ms budget on CPU with room. Log: /home/agent1/scratch/mork/U-GPEZZEPWABPVJMLV/s2-join-release.log

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-CBCY4M2MH23FPM7A refs gain core/src/thread_cpu.rs#used, server/src/stats.rs#ServerStats and server/tests/support/mod.rs#assert_tick_budget, the code that carries the tick budget on CPU time (done on this branch).
- [x] learning: L-2F3F3OPZ7SQ2PKS6 still holds for the wall clock; its refs could add server/src/stats.rs#ServerStats's `busy_cpu` as the reading that answers it (schedstat was not needed: the thread CPU clock gives the on-CPU half).
- [x] backlog: B-LCRKFUSRH743OFQ5 loses its tick-percentile half (now CPU time); the missed-tick and STEP_LIMIT bounds remain, as its note says. B-5MJ655G37MPYXPNP's re-measure on a quiet rob1 can now read `tick busy [thread cpu]`. B-7ITDDRXCNE5WEZ4V is done by this task. B-2FX4KSGVN4YCPKWC's "tick busy p99" means `busy_cpu`.
- [x] decision: the C client (client/src/platform.c#thread_cpu_ns) and the core (thread_cpu::used) each read the thread CPU clock. Settled in D-NBONQOCRU2UWE2FN's Consequences on this branch: the client also reads other threads by handle, so its clock stays in C; each language reads the system through its own platform layer, and the clock's meaning is pinned in the record. client/src/platform.h points back to core/src/thread_cpu.rs.
- [x] backlog: the wall clock also counts the sim's own waits, for a chunk load not yet done and for the desk's lock (server/src/sim.rs, server/src/residency.rs#wait_built); whether load_overruns and missed_ticks bound that wait well enough is with the owner, through the lead (review S3). Owner's call (overarching-4 sheet, judge-overruns): carried by task/tick-waits U-B4CUBGCUFJLCADF7, so no backlog item.
- [x] perf: done: the tick budget is judged on the sim thread's CPU, wall time reported beside it; two join tests now hold the budget instead of reporting it. rob1 release run of the two join tests under the new clock: CPU p99 1.2 and 1.4 ms of 8 ms (Evidence). Not done: the desk-cap re-measure, owned by B-5MJ655G37MPYXPNP. Gaps: windows thread CPU is coarse (per scheduler tick), so the budget is judged on linux only, as D-NBONQOCRU2UWE2FN already says.

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 tick busy read on the sim thread's CPU beside the wall clock; tests judge the CPU
- 2026-12-08 CI green on linux and windows (run 48156640910)
- 2026-12-08 review fixes: one budget helper in test support that also fails an unread clock; wall-clock docs name the sim's own waits; D-CBCY4M2MH23FPM7A refs and D-NBONQOCRU2UWE2FN consequence; CI green (run 48160730175)
- 2026-12-08 phase execute → finalize
- 2026-12-08 finalize: criteria hold (Evidence: CI 48160730175 and 48163493529, S2 rob1 run); harvest carried on main
