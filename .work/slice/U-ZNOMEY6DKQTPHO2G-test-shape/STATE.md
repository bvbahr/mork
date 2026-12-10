---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'A structural decision, planned, designed and reviewed before any code changes, and accepted by the owner, says: what the correctness suite may assert (no wall-clock bound), where and how performance is judged (shared scenarios measured on the reference machine, recorded per D-RD4M4XKIL3AKTVZI and compared run to run), and the rule for adding a test (extend a shared scenario first; a new one names why it could not)'
  - 'DESIGN.md inventories every wall-clock or host-timed assertion in the suite (server/tests and elsewhere) and gives each its fate: a deterministic proxy in the suite (counts, simulated time, CPU time), a measure in a shared scenario, or removal with the reason; the code then matches that inventory and rg finds no wall-clock assertion left in the suite outside its process guards'
  - A measured scenario run exists (one command), runs the shared scenarios on the reference machine under the measurement lock, judges them against their budgets, records machine, load and code, and compares with the previous run; one run of it on the reference machine is in Evidence
  - The suite's output names its slowest tests and how its time changed against main, so growth shows at each merge; AGENTS.md states the rule for adding tests and the overarching review checks it
  - Implementation reviewed by a fresh reviewer, its Must and Should findings fixed; CI green; three whole-suite runs on the build host under other sessions' load pass with no rerun, and the suite's time is within its 120 s
---

# slice/test-shape

## Purpose
Keep the test suite from running away and the game performant, without either job distorting the other: the correctness suite asserts only what comes out the same on any host, performance is judged where it can be measured, and features extend the system's shared scenarios instead of each adding its own (owner, 2026-12-10, chat; top priority).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-LCRKFUSRH743OFQ5 World tests' wall-time bounds hold only on an unloaded host and the optimised profile

### Why
Some world-test bounds measure the host rather than the code. Several hold in a debug build only because mork-core and mork-server are optimised in dev (D-RST3TMLDWCF77PJZ), and several fail under load the test does not own; a bound coupled to the profile breaks silently when the profile changes, and one that fails under outside load teaches people to rerun and can block a merge.

### Notes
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
- 2026-12-10, owner in chat (world-bounds, reframed): wall-clock bounds leave the correctness suite; performance is judged in a small set of shared scenarios measured on the reference machine; a new test extends a shared scenario before it adds one, and suite growth shows at every merge. Owner asked for a plan, design and review round on the decision, then implementation and review; top priority. Taken into slice/test-shape.


## Next
Round 1 (decision): plan and design on branch slice/test-shape, then a fresh review, then the owner's acceptance of the decision; no code until then. Round 2: implement per the design, then a fresh review.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Stopgap merged aa3f2b2a: STEP_LIMIT 60 s (a hang guard). CI 48551232365 green, 91 of 105 s (the join among seven ran past 20 s and finished instead of aborting). Main's runs at db722032 had failed on it and once on the fetch heap test (B-NX7QXJ3SLDLTOPVP).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 main's CI at db722032 failed once on allocation.rs's a_join_with_a_fetch_leaves_no_net_heap_on_the_client (3 MB left, passed on the same code before): a heap count read at a moment, after a 100 ms settle, may race a free; B-NX7QXJ3SLDLTOPVP; told to the designer for the inventory
- 2026-12-10 stopgap ahead of PLAN step 2 (main red on the join among seven twice): STEP_LIMIT 20 s -> 60 s, a hang guard only; step 2 still renames it and the other guards
- 2026-12-10 design: pass 1 (5bb914d8), review 1 (4 Must, 14 Should, 7 Nit), pass 2 (4ddc2eea), review 2 (1 Must, 11 Should, 7 Nit), pass 3 (04bb6662) answering all; the lead checked pass 3's Must (no .await between the fetch's parse and its free, core/src/net/client.rs:326-347); the decision and seven calls to the owner on drive-calls/2026-12-10-test-shape
