# Plan

Round 1 is design only. Round 2 implements these steps once the owner accepts the decision (DESIGN.md, Draft decision) and answers its questions.

Each step from 2 on:
- merges to main by itself;
- keeps the suite green and no slower;
- passes `mise run check`;
- is proved by a dispatched CI run.

The order is: stop the flakes, then make growth visible and gated, then the proxies, then the shared scenario, then the measured run (R1-15).

Already landed ahead of the plan: fix/step-limit (40fd45d2) set `STEP_LIMIT` to 60 s, as a hang guard only, after the join among seven aborted three times in five main CI runs. Step 2 builds on it.

## Steps

- [x] **1. The decision.** Recorded on main as D-XZPKTZAKR3B25SHE (f0651579), with its five amendments and slice/limits' line, after the owner's acceptance and answers (2026-12-10, all as recommended; STATE Log). The owner's comment on regressions is B-6CKU3HWAWI3IKXAE, for step 6.
  - Work: a second review if the lead wants one; then the owner's acceptance and answers on one sheet; then the lead records the decision, with only the refs that resolve today (DESIGN, Draft decision), and its five amendments on main, rewords criteria 1, 2 and 5 per owner questions 7 and 5 (DESIGN, Open questions; C4), and adds the line to slice/limits' STATE.
- [x] **2. Guards and the wall check.** `HANG_GUARD`, `Wall`, `Stopwatch`, `HangGuard`, `Spread` and `report` live in test-support/src/wall.rs, so core, capi and server share them; the wall check is scripts/wall-check.sh, which reads test code as code through an awk reader of its own (comments and strings left out, a test item to its end, the modules test code declares followed, support included), proven by scripts/wall-check-test.sh and `Wall`'s `compile_fail` doctests. Two markers beyond DESIGN's: `count` (a count no clock decides: link.rs's `busy_wall.count`, sim.rs's `load_overruns` of a stepped walk, the loads the sim waited for) and `report` (C only: a reading only printed, as C has no `Wall`). The allowlist names each window once per line that reads it, `assert_tick_budget`'s wall half among them (4a, then 6). It also holds `players_limit`'s window, slice/limits' and unchanged by the inventory, under a heading of its own, until step 5 marks its lines `measure`, as the owner chose.
  - Work:
    - `STEP_LIMIT` renamed `HANG_GUARD`, its panic giving the phase, the progress and the time since it last changed; `pump_until_with(progress, done)` beside the predicate-only form, used by the long waits (meshing, joining, walking). The step first counts the call sites it moves and writes the count here. Counted: 13 waits moved to progress, 3 through `pump_until_with` and `stand_until_with` (support) and 10 hand-written loops through `HangGuard::saw` (world.rs 8, interest.rs 1, allocation.rs 1).
    - The decision's ref `#STEP_LIMIT` becomes `#HANG_GUARD`, and `#Wall` is added.
    - The other **G** rows at `HANG_GUARD`.
    - The test content's `join_patience_ms` and `idle_timeout_ms` at 30 s, set in `start_server_on` before the test's own `change`, so the patience tests (cache.rs:379) keep theirs; the Listener's idle at `HANG_GUARD`; `STOP_WAIT_MS` at 10 s.
    - The `Wall` newtype on every helper that returns a Duration, which removes walk.rs:172's assertion (it wouldn't compile).
    - `report`.
    - The wall check in scripts/check.sh: clock reads and the product's wall statistics, in test files and in every src `*.rs` from its `#[cfg(test)]` line, with `.config/wall-windows.txt` listing today's outcome-deciding windows (link.rs:82's lateness among them).
  - Done when: check passes; a planted `assert!(t.elapsed() < …)` in a test file, a planted `stats.lateness` comparison in a src test module, and a `Wall` comparison all fail, as the step's test of the check shows; the allowlist names every window steps 4 and 5 remove.
  - Suite time: unchanged.
- [ ] **3. Growth gated and visible, and the rule.** Done but for two clauses of its done-when: the change against main, which the lead ticks on the first CI run after a main run that kept its test times; and the release world-test from a bundle, of which Evidence holds only the debug build of the same binary run outside the checkout, so it waits on the first release bundle built from main after the merge. The ledger holds 99 tests (allocation 7, doll 3, interest 2, night 10, scenarios 51, world 26), the two ignored world tests among them, found by running the server's tests against an empty ledger; support refuses a test it does not list, and `harness ledger`, a counted test.sh step, refuses a line with no reason after the seed and a key nextest does not list, so the ledger names no test that is gone (a listed test that stops starting a server stays listed until a review sees it). The ledger's refusal is support's: a test that starts a server around support, or outside `server/tests`, is not refused, and AGENTS.md says so. capi's tests stay out of it: their `StubServer` is a protocol stub of the C API's contract, not the game server, and no world phase could hold them. The junit is written by nextest's `suite` profile into the run folder, through a tool config naming the store, since nextest keeps its store in the checkout whatever the target folder; `harness suite-times` reads it, in test.sh against nothing and in CI's job summary and log (a step that fails no job) against main's last five passing runs that kept a `junit-linux` artifact (scripts/suite-times.sh).
  - Work:
    - The ledger `server/tests/servers.txt`, compiled in with `include_str!`, keyed `<CARGO_CRATE_NAME>::<test path>`, enforced in support's `start_server*` and `ScriptedClient::start*`; today's tests, ignored ones included, seeded under "before 2026-12-10, not judged" without reasons. The decision gains the ref `server/tests/servers.txt`.
    - nextest's JUnit output; `harness suite-times`; CI uploading the junit and writing the job summary against the median of main's last 5 runs (the phase lines and the targets arrive with step 5); test.sh's local summary.
    - AGENTS.md's "Adding a test" section, the overarching review's fifth item, and the unit review brief's line on the ledger's diff.
  - Done when: a dispatched CI run's summary shows the slowest tests, the added and removed tests, and the change against main; a test missing from the ledger fails with the message DESIGN gives; the release world-test from a bundle runs `players_limit` with no checkout beside it (the ledger is in the binary).
  - Why it comes this early: from here on, three parallel agents' new tests show at merge, and steps 4 and 5 can show their own effect.
- [x] **4a. Tick split, rates and CPU limits.** Rates over wall time are a `Kbit` (test-support/src/wall.rs), which prints and reports and is never compared, read over counted frames, except in the tests step 5 replaces, which compare `Traffic::sent_kbit_per_s_since`'s `u64` until then (`support::PeakRate`, `support::busiest`); the roof settles on `Replica::is_at_rest`. The low-rate stream's bound has no term for `observe`'s pull, which moves no answer forward (DESIGN.md, "Rate ceilings leave the suite").
  - Work:
    - The debug CPU figures recorded from CI and deb15-under-load logs, each labelled with its statistic (p99 or batch mean), and each limit set per call site at `max(today, 3 × worst)` (per owner question 4: in effect the tick and generation limits stay, the desk's share goes from 1.39 to about 1.56 ms, unless the loaded figures raise one); the pump's debug limit dropped. The limits' doc calls them coarse empirical guards, not portable guarantees (C4).
    - `assert_tick_budget` split. The wall half is kept as an assertion under `cfg!(not(debug_assertions))` until step 6, so release runs of `world` keep it when it is deployed.
    - Per owner question 7 (recommended, pacer-check; C4, C4b): the low-rate stream's timing smoke check, with its clock started and the served-bytes count read before the first want, and both read again when every chunk is resident; the bound derived from pacer.rs (grain, `time_of`'s rounding, `observe`'s pull bounded by the transport's send window) and written in the test's doc, marked `guard`; `elapsed > 2 × WINDOW` replaced by it; a mutation with the pacer bypassed shown to fail on the build host, as evidence there, not a guarantee. If no bound derives tight enough to fail that mutation, a charge-count invariant instead, or the question back to the owner; every wire-rate ceiling, whole-phase and peak (20 ms, 500 ms), printed with `report`. If the owner picks keep-phase instead, the ceilings are judged over a stated interval with the allowances DESIGN names, marked `ceiling`. link.rs:62's rate line removed, since link.rs:55-57 hold the bytes per tick.
    - The pushed-back inputs stamped at `lead − 1`.
    - The edit-cost test's idle ticks counted; the roof's settle on counters.
- [x] **4b. Allocation.** `load_fetched` frees its scratch on every way out, the protocol and cache failures included, which end the session either way. The three tests whose names still say "no net heap" keep them, as a learning's ref names one; step 5 renames them (STATE, Harvest).
  - Work:
    - The fetch stage's synchronous section (core/src/net/client.rs:326-347) moved into `load_fetched`, with no change in behaviour, and its doc saying it must stay free of `.await`. The decision gains the ref `core/src/net/client.rs#load_fetched`.
    - A core test of it with the counting allocator: the thread's live bytes fall by at least the scratch's capacity and `scratch.capacity() == 0`, for a payload that loads, one that doesn't, and one whose identity differs.
    - The fetch test keeps its events and `report`s its `ClientNetwork` growth; `serving_content_…` and `steady_ticks_…` `report` their network floors, keep their sim and generation counts, and run on tick-counted spans.
    - The leave-and-join test on events.
    - `settled` removed.
  - Done when: the windows leave the allowlist; the `load_fetched` test fails when a planted line keeps the parse or the scratch; the allocation tests pass 20 runs in a row on deb15 under load (`cargo nextest run --test allocation` repeated). This closes the lead's backlog item on CI run 48548226154.
- [x] **4c. Races.** Terrain waits on the server having sent every answer the centre's want is owed (`chunks_served`), which is stronger than the conditioner's count DESIGN named and needs no link latency: the answers and the refusals share one ordered stream. The inbox test waits on the core's count of answers that waited for a buffer (`Shared::parks_waited`, test builds only).
  - Work: supervise.rs's FIFO; wait.rs's injected clock; terrain.rs's wait on the server's served count; `leaving_while_answers_…` on the core's `parks_waited`; prune-builds-test.sh's FIFO.
  - Done when: they leave the allowlist.
- [x] **5. `support::world`, `world::crowd` and `world::viewer`.** Each done-when has its evidence in STATE; the release smoke run was first at bb63ffdb, and again at b2a132e6 after the review's fixes changed the scenario's walk check and figures. The `joined` latency guard (17fb9526) came after that run and is covered by CI only (48671175029), not by a smoke run. The dig's clean and lossy tests stay: the crowd's build phase holds neither the clients' agreement on every chunk, nor a settle per round, nor a lossy link. The targets are held by `harness suite-targets` in test.sh on CI, beside the 105 s hold, as the summary step fails no job (`continue-on-error`, step 3); `suite-times` shows them. The inbox test went: its one leak a plant could reach, the reader's channel left unfreed, it did not see, and the core test above it does.
  - Work:
    - First, a prototype of the two tests run on CI. Their time target is set from that run, 1.5 × its time, pinned in a tracked file `suite-times` reads and written here; it moves only in a reviewed commit with its reason (C4). The median of main's last 5 runs is shown beside it, not gated.
    - Then, in one commit, the shared setup, the two tests with `phase.<name>.seconds` per phase and the release-only asserts of the tests they replace under `cfg!(not(debug_assertions))`, and the deletion of the seven tests they merge (DESIGN's world.rs table, "merged"), with their ledger entries going.
    - `scenario::world` (ignored) printing every figure DESIGN lists.
    - `Traffic::sent_kbit_per_s_since` goes with the tests that compare its `u64`, so no rate over wall time is left to compare outside `measure`: `players_trial::steady_kbit`, slice/limits' trial, still computes its own from `Traffic`'s bytes and `.age`, marked `measure`, beside the core's `Traffic::sent_kbit_per_s`.
    - `leaving_while_answers_wait_for_inbox_buffers_leaks_none` settled (fix-verify S3): either it fails on a planted leak of a buffer at a session's end, or it goes, its leak shown impossible by construction where the code says so. It passed with four plants (STATE, Harvest). The session's end waiting for its aborted reader is held by a core test of its own (`client.rs` `a_reader_aborted_while_it_runs_has_its_buffer_freed`), not by this one.
    - `suite-times` printing the phases and crowd's and viewer's targets, and `suite-targets` failing CI's run when either is over its pinned target (.config/test-targets.txt).
    - The `world` nextest override; the priority-10 override revisited: it stays, as without it core's tests started beside the viewer's join on CI. Crowd and viewer start first, one at a time (STATE, Evidence).
    - The three allocation tests renamed for what they hold, the lead's word (STATE, Harvest).
    - The allowlist down to its "4a, then 6" section, which step 6 empties.
    - The `measure` marker in the wall check (the owner's answer on drive-calls/2026-12-10-test-shape-markers), with its plant in wall-check-test.sh: put on `players_limit`'s nine lines as comments with no change to the trial, which leave the allowlist's heading of their own, and on `scenario::world`'s readings.
    - The decision gains the ref `server/tests/support/world.rs`.
  - Done when:
    - CI green;
    - `suite-times` shows the test count and world.rs's test-seconds down against main;
    - a release `world.sh --ignored --exact scenario::world` on the build host prints every figure, as a smoke run, not a measurement;
    - the dig clean and lossy tests are either folded into the build phase with every assertion they hold, or stay, and the step says which.
- [ ] **6. The measured run.**
  - Work:
    - `scenarios` in bundle-run.sh and scripts/scenarios.sh, listed as drawn and measured; `scenario-world`, `world` alone, undrawn.
    - `harness scenarios judge|record|compare` with the baseline, the anchor, the fixed shares and the zero counts' allowance (C4): `judge` runs only on a valid run (void first); a valid run over budget is recorded failed at once, `load_overruns` or `missed_ticks` above 0 included; `compare` records the run ids of the references it used, and a confirming run is compared with those same ids; an unconfirmed run enters no baseline.
    - The results store (owner question 1), one immutable entry per run with its report, stamp, logs and kind (main, branch, bisect); void runs recorded as void; a coverage cursor per scenario (C4b).
    - The server's budgets added to trials.json's `budgets`, as agreed with slice/limits.
    - bench leaving the run lists.
    - The release-only wall assertions kept in 4a and 5 deleted, in the same merge that makes `judge` hold their budgets, which empties the allowlist.
    - The daily run: a systemd user timer on the build host (`mork-scenarios.timer`) that skips a day only when no void retry or confirmation is outstanding and every commit since each scenario's coverage cursor (its last valid main-line measurement; void, branch and bisect runs never move it) changed only `.work/` or Markdown outside `content/` (DESIGN's exclusion list; `Cargo.toml`, `Cargo.lock`, build config, asset pins, `.github/`, `.githooks/` and `.claude/` count; C4b), the cap of 4 scenario runs a day with void attempts that held the lock counted, the order of a day's runs (units' claims, confirmations, bisect midpoints), and the confirming rerun before filing, written into AGENTS.md's Drive (per owner question 6; C4). AGENTS.md's "Adding a test" says a unit's claim uses the smallest existing measured run that answers it.
    - The decision gains the refs `scripts/scenarios.sh` and `tools/harness/src/scenarios/mod.rs`.
    - Landed on the branch (STATE, Evidence): all of the Work above but the refs, which are the lead's to add on main. What is left is on the reference machine and the build host: the two runs, the anchor, the store's host config and the timer's install and first run. The store's config and the timer's install are done; the first two runs broke, on `frame-unsynced`'s missing `resident` and on a walk check (STATE, Next).
  - Done when: two `mise run deploy U-ZNOMEY6DKQTPHO2G scenarios` runs on the reference machine, judged, recorded and compared, are in Evidence, with the first pinned as the anchor and the run's cost recorded; the timer's first run is in Evidence.
- [ ] **7. Close-out.**
  - Work: a fresh review of the implementation, its Must and Should findings fixed; CI green; three whole-suite runs on the build host under other sessions' load pass with no rerun; the 120 s as owner question 5 settles it (recommended: judged by task/suite-stamp's first measured run of main after this slice's merges, and the close says the judgement is still pending if that run does not exist yet; a miss on deb15's first counted run goes to the owner's existing review (C4b); the other answers keep the slice open until a judged run of the final suite exists, which waits on the owner's powersave step; C4); `dev-proc check` passing with the decision's full set of refs; the step cues ("slice/test-shape's step N", "its PLAN.md") removed from the decisions, D-XZPKTZAKR3B25SHE's Context line on the state after step 6 with them, as the slice's PLAN goes at finalize.
  - Work (overarching review 33): once step 6 has landed, the "slice/test-shape's step N" cues go from D-XZPKTZAKR3B25SHE, D-CBCY4M2MH23FPM7A, D-NQZOY45L24TQMRQ7, D-4DCUEZRCVRYPM5K4, D-RST3TMLDWCF77PJZ and D-N7G7P7MV55V2NHX2, each sentence left in its state after step 6. The report gives the lead each sentence as it becomes, and the lead edits the records on main. The branch's own cues go with them (overarching review 34, finding 11): `scripts/wall-check.sh`'s header ("until the step of slice/test-shape that removes it") and `.config/wall-windows.txt`'s ("its PLAN.md"), which, once step 6 has emptied the list, name what the list is for without the slice. Done on main by fix/review-35 (overarching review 35, finding 1): each of the six decisions' sentences tells the state after step 6, with D-XZPKTZAKR3B25SHE's Context line and its "in any build" CPU limits; `.config/wall-windows.txt`'s header was already clean.
  - Work (fix2-verify Nit 3): scripts/wall-check.sh's header says how the allowlist's entries go in the state step 6 leaves it, without "the step of slice/test-shape that removes it". Done by fix/review-35 (finding 3).
  - Done when: none of those decisions, and no code, names a test-shape step any more.

## Risk to the suite budget, and how main stays green

On CI the undrawn steps take 77 to 80 s of their 105 s hold, and the whole suite takes 119 to 122 s. On deb15, at load about 2, the suite took 97 s (this design's run). Each step's effect on that:

| Step | Effect on suite time |
|---|---|
| 2 | none |
| 3 | adds only the junit write and the summary, read in the counted rust tests step in milliseconds |
| 4a to 4c | shorten spans and remove sleeps (2 s, 1.1 s, 150 ms); on CI the rust tests still rose 8 s, two meshing tests slower beside busier neighbours (STATE, Evidence) |
| 5 | replaces five eight-client setups with two setups (about 55 test-seconds over seven tests today) |
| 6 | runs outside the suite |

The one risk is step 5's tests becoming the Rust step's critical path. The prototype on CI sets their target before the merge, the two tests run one at a time, and a test that misses its target splits again before it merges. CI's 105 s hold stays as the tripwire throughout.

The release limits stay asserted, in the existing tests from 4a and in `world::crowd` and `world::viewer` from step 5, until step 6 judges them as figures. They hold when `world` is deployed, as today; nothing runs them per merge (R2-9).

One budget loses its check for a while: the rate ceilings, steady 256 and burst 8,000 kbit/s. Until step 5 the tests it replaces compared `sent_kbit_per_s_since`'s `u64` against them in every build; from step 5 a rate over wall time is a `Kbit`, which nothing compares, so `world::crowd`, `world::viewer` and `scenario::world` print them as figures that nothing judges until step 6's `scenarios judge` holds them. Keeping them asserted would take a comparable rate back, the one thing the decision's type rules out, for a span of one step. A stream that grows past its ceiling in that span shows in the printed figures, and step 6's first judged run catches it.

Part of it stays unchecked after step 6: the roof's rates. The roof tests (`world::roof`) print `world.roof.clean.burst` and `.lossy.burst` and the steady rate under a standing roof, and no measured run gives them, as `scenario::world` has no roof phase: one needs the roof's own world (a followed volume under a layer it never sees), its settle on the replica at rest and a lossy link, a phase of its own rather than a cheap addition. Until one exists, a roof that streams past its ceiling shows only in the suite's printed figures. The owner chose to add the phase (2026-12-11, scenario-budgets sheet), as task/roof-phase (U-OA7MLCV5IOAJXYP6), outside this slice.

Main stays green because each step merges only on a green dispatched CI run. Steps 2 and 4 remove the known flakes before step 5's larger change.

## Verification

| Criterion | Shown by |
|---|---|
| 1 | The decision recorded on main after the owner's acceptance, the criterion reworded per owner question 7 (step 1) |
| 2 | DESIGN.md's inventory; the wall check passing with `.config/wall-windows.txt` empty (steps 2, 4 and 5); as owner question 7 rewords it |
| 3 | Two judged, recorded and compared `scenarios` runs in Evidence (step 6) |
| 4 | A CI job summary with the slowest tests and the change against main; the ledger; AGENTS.md's rule and the review item (step 3); crowd's and viewer's phases and targets (step 5) |
| 5 | As owner question 5 rewords it (step 7) |
