---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'A structural decision, planned, designed and reviewed before any code changes, and accepted by the owner, says: what the correctness suite may assert (no wall-clock bound but hang guards and lower bounds on timers the code owns), where and how performance is judged (shared scenarios measured on the reference machine, recorded per D-RD4M4XKIL3AKTVZI and compared run to run), and the rule for adding a test (extend a shared scenario first; a new one names why it could not)'
  - 'DESIGN.md inventories every wall-clock or host-timed assertion in the suite (server/tests and elsewhere) and gives each its fate: a deterministic proxy in the suite (counts, simulated time, CPU time), a measure in a shared scenario, or removal with the reason; the code then matches that inventory and rg finds no wall-clock assertion left in the suite outside its hang guards and its lower bounds on timers the code owns'
  - A measured scenario run exists (one command), runs the shared scenarios on the reference machine under the measurement lock, judges them against their budgets, records machine, load and code, and compares with the previous run; one run of it on the reference machine is in Evidence
  - The suite's output names its slowest tests and how its time changed against main, so growth shows at each merge; AGENTS.md states the rule for adding tests and the overarching review checks it
  - Implementation reviewed by a fresh reviewer, its Must and Should findings fixed; CI green; three whole-suite runs on the build host under other sessions' load pass with no rerun; the final suite's 120 s is judged by task/suite-stamp's first measured run of main after this slice's merges.
---

# slice/test-shape

## Purpose
Keep the test suite from running away and the game performant, without either job distorting the other: the correctness suite asserts only what comes out the same on any host, performance is judged where it can be measured, and features extend the system's shared scenarios instead of each adding its own (owner, 2026-12-10, chat; top priority).

## Scope
In:
- Every wall-clock or host-timed assertion in the suite and its fate (DESIGN.md, Inventory).
- The rule for wall time and events in test code, and its check.
- The canonical `world` scenario in check and measure modes.
- The `scenarios` measured run, with its budgets file, record and comparison.
- Per-test growth shown at merge.
- CI's time verdicts.
- AGENTS.md's rule for adding a test, and the overarching review's check of it.

Out:
- The suite's 120 s judgement on the build host (task/suite-stamp, kept as it is).
- The trials' walks (slice/limits).
- New budgets: these stay the owner's, in D-CBCY4M2MH23FPM7A.
- A stepped sim clock for tests (DESIGN.md, Alternatives).

## Context & constraints
What is already true, and must stay true:
- Budgets are D-CBCY4M2MH23FPM7A's, judged on the reference machine (D-RU5OXNOXJ2EKDEIZ), which builds nothing.
- Measured runs go through budget.sh's gate and are void under load (D-V5L3RY3OGNJDL3DT).
- Every test runs in its own process (D-LBWFFPODJ6TRMWGB).
- The whole suite gets 120 s on the build host (D-4DCUEZRCVRYPM5K4).

Resources: deploy, bundle-run, the harness's stamp, verdict and trial code, which this slice reuses rather than replaces.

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
Step 3 is done on slice/test-shape, its pi review (review-step3.md: 0 Must, 6 Should, 8 Nit) fixed there. The first CI run on main after the merge keeps the test times every later summary holds itself against; the lead ticks step 3's comparison clause on the first run that shows it, and its bundle clause on the first release bundle from main that runs `players_limit` out of a checkout. Step 4a is done; then PLAN step 4b. Step 5 brings the `measure` marker the owner chose for players_limit (Log). Step 6 must also answer the owner's regression comment (B-6CKU3HWAWI3IKXAE).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Baseline, 2026-12-10: one whole suite on deb15 at 249fc8fe (load 0.75 at start, 2 to 4.6 during; not judged, since it ran under schedutil without the lock).
  - Suite: 97 s of 120; rust tests 38 s; 707 passed, 5 skipped.
  - world.rs: 25 tests, 138.9 of 267.1 test-seconds.
  - Slowest: `a_join_among_seven_idle_players_misses_no_tick` 21.9 s, then the view distance walked, 18.6 s.
  - Log: /tmp/claude-1002/s/904752232464/scratchpad/test-shape-suite.log (scratch).
- CI baselines: run 48545518480 (suite 119 of 120 s, undrawn 78 of 105, nextest 57.5 s); 48542600823 (122 s); 48535547901 (121 s); 48538913471 (SIGABRT at world.rs:968, `STEP_LIMIT`); 48548226154 (the no-net-heap-after-fetch failure).
- Stopgap merged aa3f2b2a: STEP_LIMIT 60 s (a hang guard). CI 48551232365 green, 91 of 105 s (the join among seven ran past 20 s and finished instead of aborting). Main's runs at db722032 had failed on it and once on the fetch heap test (B-NX7QXJ3SLDLTOPVP).

- Step 2, 2026-12-10, on deb15 (not judged, no lock): `mise run check` passes (wall check 0 s of check's 18 s); `mise run test` passes, the suite 82 s of 120, rust tests 20 s, 719 passed and 5 skipped, slowest the view distance walked at 14.1 s and the join among seven at 12.6 s. Suite time unchanged against the baseline above (97 s, rust tests 38 s, under more load).
  - The wall check's own test (scripts/wall-check-test.sh, a test.sh step) fails a planted `assert!(t.elapsed() < Duration::from_secs(5))` in a tests file, a planted `stats.lateness.percentile(0.5) < PERIOD` in a src test module (and not the same read before `#[cfg(test)]`), a test module in a file not named tests, and a stale allowlist entry; it passes marked reads, listed windows and support. `Wall`'s comparisons with itself and with a Duration, and taking its Duration out, are `compile_fail` doctests (test-support/src/wall.rs), run by the doc tests step.
  - CI run 48594168558 at e18cad38: linux and windows green; suite 114 of 120 s, nextest 55.7 s, 719 passed (baseline 48545518480: 119 s, nextest 57.5 s).
  - After review (the coordinator's eight holes): the check reads code through an awk reader (in wall-check.sh, as scripts/ holds only shell), so a line that only looks like a comment, a comment closed before code, `recv_timeout`/`wait_timeout`/`park_timeout`, `duration_since`, `clock::now_ns`, `load_overruns`/`missed_ticks`, support, `#[cfg(test)] mod x;` on one line, a `pub(crate)` or `#[path]` test module, a second identical window, a marker line with more on it and a Rust `report` are all caught; wall-check-test.sh plants each, and every new case fails against the check as it was at e18cad38. 77 windows listed, one per reading line. Local: check 17 s, suite 69 s of 120 (719 passed), the check and its test clean under mawk and busybox awk. CI 48601458780 at 494fc7d7: linux and windows green, wall check 2 s, suite 128 s against the 120 s it reports (nextest 59.1 s, against 55.7 s at e18cad38), with no change in this round a test's run depends on.
  - .config/wall-windows.txt lists 4a's, 4b's, 4c's and 5's windows by step, link.rs:62 and :82 among them, and `players_limit`'s under a heading of its own.
- Step 3, 2026-12-10, on deb15 (not judged, no lock): `mise run check` passes (26 s of 60); `mise run test` passes, the suite 78 s of 120, rust tests 19 s, 737 passed and 5 skipped, the server ledger step 0 s, and the local summary printed after the rust tests (737 tests, 212.5 test-seconds, the slowest the eight walkers at 13.6 s).
  - A test dropped from the ledger fails with DESIGN's message (then "extend a `world` phase …"; after the review "this test starts a server; extend a shared scenario, or add `interest::a_chunk_let_go_is_followed_no_longer` to server/tests/servers.txt with the reason no shared scenario holds it", and DESIGN with it); `harness ledger` fails a key no test has ("it names tests there are not, to remove from it: world::no_such_test") and a line after the seed with no reason.
  - Not the release world-test from a bundle, which was not built: the debug build of the same test binary (`cargo test -p mork-server --test world --no-run`), copied out of the checkout into a folder of its own and run there with only MORK_CONTENT and `--test-threads 1`, as world.sh runs it, ran `players_limit` at 2 players (trial: holds, 55 s). The ledger is `include_str!`'d into either build alike, and libtest names the test's thread at `--test-threads 1` too.
  - The slow-builder guard in sim.rs (its margin, the lead's settlement): with a probe, since removed, a tick of the one player's walk took 8 µs at the median and 30 µs at most, against the builder's 3 ms sleep a load; 152 of the 160 ticks waited for a load.
  - CI 48608549796 at fab84070: linux and windows green; suite 129 s against the 120 s it reports, undrawn 83 of 105, nextest 61.7 s, 737 passed. The junit was kept as `junit-linux`, and the job summary shows the count, test-seconds and slowest tests; none of main's last five runs kept test times yet, each named so in the step's log, so the change against main first shows on a run after step 3 is on main. The same report against this run's kept junit, from the local run, shows every column: 737 against 737 tests, 212.5 against 234.9 test-seconds, each slow test's change, none added or removed.
- Step 4a, 2026-12-10, on deb15 (not judged, no lock): `mise run check` passes (23 s of 60, wall check 1 s); `mise run test` passes, the suite 76 s of 120, rust tests 21 s, 740 passed and 5 skipped, under load 0.8 to 4.6.
  - Debug figures for the limits, each the worst p99 at its call site in the suite's world tests run under other sessions' load 3 to 10 (debug, core and server optimised per D-RST3TMLDWCF77PJZ): tick CPU p99 4.93 ms (a tick full of edits; the roof 1.25 ms, the view distance walked 1.2 ms, eight walking 615 µs, the joins 375 to 508 µs, clients agreeing 319 to 327 µs) against 33.3 ms, which stays; generation work p99 1.85 ms (eight walking; otherwise 600 to 671 µs) against 100 ms, which stays; an edit's mean CPU 138 µs at worst (a fresh chunk each) against the 1.56 ms the debug build is now held to, 3 × D-RST3's 0.52 ms; the pump's p99 55 to 94 µs, its debug limit dropped. CI hides a passing test's output, so CI's figures are its Scenarios step's (run 48614668190: tick p99 at most 303 µs, generation 159 µs, pump 871 µs), the C client's scripts, not these call sites.
  - The pacer check: with the pacer bypassed (`session.rs`'s `pacer.is_due` taken as always true), the low-rate test failed 3 of 3 ("the stream took 97.7 ms, less than the pacer spaces it by, 802.1 ms"); paced, it took 2.39 to 2.42 s against a bound of 1.57 s, 3 of 3, peak 298 to 303 kbit/s over 500 ms windows. Evidence on deb15, not a guarantee (DESIGN.md).
  - The roof settles on the replica at rest in 3.0 to 3.2 s after the first voxel; it streamed at 437 to 449 kbit/s, steady 85 to 86 kbit/s, printed as `figure` lines.
- Step 2 merged to main after review (fable) and its fixes: CI 48601458780 green at 494fc7d7; check and suite green on the merge with main, where task/hand's hang guard in server/tests/night.rs took HANG_GUARD and its marker.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: once the owner accepts it, the lead records DESIGN.md's draft decision on main, as structural ("The suite asserts no host's speed, past a few named margins; …"). D-XZPKTZAKR3B25SHE, f0651579; so are the amendments and the slice/limits line below.
- [x] decision: amend D-4DCUEZRCVRYPM5K4's Consequences: growth shows at every merge, with the ledger; the 105 s hold stays as the aggregate non-drawn suite-time gate, or goes, per owner question 2; crowd's and viewer's pinned targets gate those two tests.
- [x] decision: record the draft decision at step 1 with only the refs that resolve on main today (DESIGN.md, Draft decision); each step adds its own refs.
- [x] decision: amend D-CBCY4M2MH23FPM7A. In its Decision, "the standing frame scenario and the bench" becomes "… and the world scenario", and "A counting-allocator test holds steady play to no heap growth" becomes the sim and generation threads held to no allocation, with the network runtime's live bytes a `world` figure. In its Consequences, `load_overruns` and `missed_ticks` are `world` figures, not suite assertions.
- [x] decision: amend D-NQZOY45L24TQMRQ7's Decision: sim and generation held to no allocation, seat reuse to none, the fetch stage's free asserted on its own thread, and the network runtime's live bytes a `world` figure, because no event orders quinn's frees.
- [x] decision: amend D-RST3TMLDWCF77PJZ's Why and Consequences: the tests no longer measure the game's timing; the release-only bounds are held in the measured `world` scenario.
- [x] decision: amend D-N7G7P7MV55V2NHX2: a breach or regression found after a unit closed, and confirmed by a second valid run against the same references, is a performance backlog item the lead files, naming the commit or range; a unit's claim uses the smallest existing measured run that answers it.
- [x] decision: on the owner's answers to questions 5 and 7, reword criteria 1, 2 and 5 as DESIGN.md proposes (done on the branch, 2026-12-10, at the lead's word).
- [ ] learning: a hang guard set at about 2× normal acts as a wall bound. `STEP_LIMIT` (20 s) against a 10 to 11 s CI test aborted CI run 48538913471. Set guards from the slowest run seen, several times over.
- [ ] learning: a count is host-independent only when it is read after an event the code emits after the free, on the thread that frees or ordered after it. A shared group's byte total is not, because the counting allocator charges a free to the freeing thread and quinn frees connection state in its driver after a drain timer, with no hook. A quiet window (allocation.rs `settled`, 100 ms) or a read at a moment, raced by another thread's frees, is host-timed. Nor can a size threshold pick out a payload: each join opens a quinn endpoint whose receive buffer is one block of 1,472 × 64 GRO segments × 32 = 3,014,656 bytes when the kernel accepts `UDP_GRO`, 47,104 without, against a test payload of about 24 KB. That block, still live when the fetched join was read, is the cause of CI run 48548226154 (fetched +3,060,066 bytes against cached [-71, 1561, 1539, 1511, 25]). Assert a free where the code orders it: a section with no `.await` runs on one thread, so that thread's own live bytes hold it.
- [ ] learning: the build host's awk is mawk and CI's is gawk, which takes a `-v` value's backslashes for escapes: a regex passed that way broke only on CI (run 48600371115), and silently, as `< <(…)` drops the command's status. Pass a pattern through `ENVIRON`, and read a tool's output through `$(…)`, which `inherit_errexit` fails on.
- [ ] backlog: the lead's item on the no-net-heap-after-fetch failure (coordinator, 2026-12-10) is answered by DESIGN.md's allocation.rs:480 row and closes with PLAN step 4b.
- [ ] backlog: B-C3LCB4HC637CIQQK (the scenario lines of passing tests) is absorbed by the measured run's `figure` lines and report. Close it at step 6.
- [ ] backlog: B-5MJ655G37MPYXPNP's figure moves to `world`'s desk phase. Note that in the item at step 6.
- [ ] backlog: overarching review 5's rename request for the two joins tests is settled by step 5, which merges them into `world::crowd`'s join phase.
- [ ] backlog: the drawn evidence visits in CI's Scenarios step (doll-grounded, sky × 4, crowd, pitch, walkers, action, first-person) are one visit per feature, the drawn side of the accretion. Fold them into `frame`'s visit as steps with shots (DESIGN.md, Inventory, Elsewhere).
- [ ] backlog: a stepped sim clock for tests, if a count proxy flakes (DESIGN.md, Alternatives).
- [ ] decision: D-XZPKTZAKR3B25SHE gains the refs `server/tests/servers.txt` and `scripts/suite-times.sh` (step 3), for the lead to apply on main.
- [ ] backlog: review-step3 N1, a new test listed under the seed's heading with no reason is refused by nothing mechanical; only the review of the diff sees where it went. Refusing it needs the seed frozen, by a pinned count or its keys as of 2026-12-10 in the harness, which this step did not judge worth its upkeep while the reviews read the ledger's diff; the seed shrinks as step 5 merges tests.
- [ ] learning: nextest keeps its store, junit reports included, under the workspace's `target/nextest` whatever CARGO_TARGET_DIR or `--target-dir` say, and has no environment variable for it; a tool config passed as `--tool-config-file <name>:<abs path>` with `[store] dir` moves it (scripts/test.sh).
- [x] process: add a line to slice/limits' STATE: `scenarios` reads trials.json's `budgets`, and the server's figures are added there (DESIGN.md, slice/limits).
- [ ] backlog: bench.sh is retired once `world`'s measured run is in Evidence (step 6). Check the backlog items that cite bench.
- [ ] learning: CI's log holds no figure a passing Rust test prints: nextest shows a passing test's output only with `--success-output`, which the suite profile leaves off. Debug figures for a limit come from a local loaded run, or from CI's Scenarios step, which times the C client's scripts and not the suite's call sites (step 4a).
- [ ] backlog: in the low-rate stream at 300 kbit/s the client asked again in full for 47 of its 48 edited chunks, against 7 or 8 with the pacer bypassed (world.rs `a_low_stream_rate_holds_…` prints the count). The answers paced behind a want seem to reach the client after something that makes it ask again; each costs a want and a second answer on a link already slow. Worth finding why.
- [ ] decision: D-XZPKTZAKR3B25SHE gains the ref `test-support/src/wall.rs#Kbit` (step 4a), for the lead to apply on main.
- [ ] perf: design round only, so nothing is measured yet. The design moves every wall-time budget check into the `world` and `frame` measured runs on the reference machine, run once a day on main's head and on demand. Until step 6 the release limits stay asserted in the tests `world.sh` runs, crowd and viewer included.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 main's CI at db722032 failed once on allocation.rs's a_join_with_a_fetch_leaves_no_net_heap_on_the_client (3 MB left, passed on the same code before): a heap count read at a moment, after a 100 ms settle, may race a free; B-NX7QXJ3SLDLTOPVP; told to the designer for the inventory
- 2026-12-10 round 1: DESIGN.md and PLAN.md written; the inventory covers settle windows and moment reads after the coordinator's report of CI run 48548226154
- 2026-12-10 design review 1 (review-design-1.md): 4 Must, 14 Should, 7 Nit; design pass 2 answers each
- 2026-12-10 design review 2 (review-design-2.md): 1 Must, 11 Should, 7 Nit; design pass 3 answers each: the size-keyed count is replaced by a thread test of the fetch stage's free, phases are timed and gated, the ledger is compiled in and grandfathered, MAD is cut
- 2026-12-10 stopgap ahead of PLAN step 2 (main red on the join among seven twice): STEP_LIMIT 20 s -> 60 s, a hang guard only; step 2 still renames it and the other guards
- 2026-12-10 design: pass 1 (5bb914d8), review 1 (4 Must, 14 Should, 7 Nit), pass 2 (4ddc2eea), review 2 (1 Must, 11 Should, 7 Nit), pass 3 (04bb6662) answering all; the lead checked pass 3's Must (no .await between the fetch's parse and its free, core/src/net/client.rs:326-347); the decision and seven calls to the owner on drive-calls/2026-12-10-test-shape
- 2026-12-10 design pass 4: an independent check of the owner sheet's recommendations (1 agree, 6 with changes, 1 disagree), each point verified against the code: rate ceilings leave the suite for a pacer lower bound (pacer.rs charges after sending, so no whole-phase invariant), crowd and viewer targets pinned, breaches recorded failed at once with frozen references, the cadence's skip rule by exclusion and its costs stated, the CPU limits labelled as provisional coarse guards, the "any host" exceptions named; the sheet rewritten to match
- 2026-12-10 design pass 4b: a second check of the sheet (4 agree, 4 with changes): the pacer check named a timing smoke check with matched events and a derived bound, coverage cursors per scenario that void, branch and bisect runs never move, the skip's exclusions narrowed to records and docs, a miss on deb15's first counted run left to the owner's review; the sheet rewritten to match
- 2026-12-10 owner's answers (drive-calls/2026-12-10-test-shape, all as recommended): decision accept ("this works as long as we're pre-pre-alpha"); results-store shelf ("tracked": the dert shelf's git repo, synced to its origin); ci-105 keep; regression flag-rerun ("but we must also have a mechanism to evaluate if we actually need to move the limits"); cpu-limits max-3x; criterion-5 reword; cadence daily; rate-ceilings pacer-check. Criteria 1, 2 and 5 reworded to match; hold released; the lead records the decision and its amendments on main
- 2026-12-10 PLAN step 2 done: the guards at `HANG_GUARD` with progress in 13 waits, `Wall` on every measuring helper (walk.rs:172's assertion gone), the test servers' join and idle patience at 30 s, the wall check in check.sh with its allowlist; the decision's refs move to test-support/src/wall.rs (`#HANG_GUARD`, `#Wall`), for the lead to apply on main
- 2026-12-10 the lead settled the markers (an independent check of drive-calls/2026-12-10-test-shape-markers): `count` and `report` stay, as the decision allows counts read after an event and printed figures; DESIGN's marker table matches the check (no `ceiling`, the owner chose pacer-check); sim.rs's slow-builder guard names its margin (a tick of 8 to 30 µs against the builder's 3 ms a load); a marker for a printed Rust wall statistic waits on the owner's players_limit answer, in step 5; step 5 leaves the allowlist's "4a, then 6" section for step 6
- 2026-12-10 PLAN step 3 done: the server ledger (99 tests seeded unjudged, refused at the start of a server, kept to the listed tests by `harness ledger`), each test's time kept per run and shown in test.sh and in CI's job summary against main's last five runs, and AGENTS.md's rule for adding a test with the reviews that read both; the decision gains `server/tests/servers.txt` and `scripts/suite-times.sh`, for the lead to apply on main
- 2026-12-10 step 3's review (review-step3.md, through pi: 0 Must, 6 Should, 8 Nit) fixed: the test-times step fails no job and writes its summary to the log too; a failure to read main's runs is said in the summary and fails the step, only a run without the artifact is quiet; step 3 unticked until the change against main shows on CI; sim.rs's comment keeps the argument and STATE the figures; AGENTS.md states where the ledger's refusal ends and where the test times are read; the panic speaks of a shared scenario and of a thread not the test's; the ledger keys by crate name on both sides; the summary says a branch behind main shows main's newer tests as removed; test.sh shows the times of a failed run too. N1 to Harvest
- 2026-12-10 review 32's record findings on this slice's decisions fixed, at the lead's word: the network live bytes' steps (4b printed, 5 `world`, 6 compared) in D-CBCY4M2MH23FPM7A and D-NQZOY45L24TQMRQ7; D-XZPKTZAKR3B25SHE's Context says the Decision is the state after step 6, with step cues as extras; D-4DCUEZRCVRYPM5K4 and D-RST3TMLDWCF77PJZ name the "4a, then 6" entries; step 7 removes the cues at the close; B-7YKVF46JR7RUJEPJ cites no dropped id
- 2026-12-10 owner, test-shape-markers sheet (2026-12-10): players-limit = measure-marker: the wall check learns a marker for a measurement; test-shape puts it on players_limit's nine lines as comments with no change to the trial, and uses it in step 5.
- 2026-12-10 DESIGN's marker table and PLAN steps 2 and 5 take the owner's `measure` marker
- 2026-12-10 PLAN step 4a done: the tick budget's wall half (`load_overruns`, `missed_ticks`) held in release builds only; the debug CPU limits labelled coarse empirical guards and set at `max(today, 3 × worst)` from loaded deb15 figures (the per-edit share to 1.56 ms, the pump's debug limit dropped); every wire rate a printed `Kbit` figure over counted frames; the low-rate stream held to the pacer's derived spacing, shown to fail with the pacer bypassed; link.rs's rate and lateness lines removed; the pushed-back inputs stamped at `lead − 1`; the edit cost's idle ticks counted; the roof settled on `Replica::is_at_rest`. The allowlist's 4a section is gone
- 2026-12-10 step 3's pi verify (the coordinator's): suite-times.sh asks the API whether a run of main kept an unexpired `junit-linux` before downloading it, and keeps gh's stderr out of what it reads; step 3's bundle clause listed as open beside the comparison; the counted step, ci.yml's comment, D-NQZOY45L24TQMRQ7's sentence and DESIGN's crate-name bullet reworded
