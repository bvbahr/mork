# Plan

Round 1 (this branch) is design only. Round 2 implements the steps below once the owner accepts the decision (DESIGN.md, Draft decision) and answers its questions.

Each step from 2 on:
- merges to main by itself;
- leaves the suite green and no slower;
- passes `mise run check`;
- is proved by a dispatched CI run.

The steps are ordered by flake relief first, then by dependency.

## Steps

- [ ] **1. The decision.**
  - Work: a fresh review of DESIGN.md through pi, its Must and Should findings fixed, then the owner's acceptance and answers on one sheet.
  - Done when: the lead records the decision on main, and the amendments to D-4DCUEZRCVRYPM5K4 and D-CBCY4M2MH23FPM7A follow (Harvest).
- [ ] **2. Hang guards and the wall check.**
  - Work:
    - `HANG_GUARD` (60 s) replaces `STEP_LIMIT` (support:55) and the other guards the inventory marks **G**.
    - The `report` helper and the `// wall:` markers on today's guards, paces and prints.
    - The wall check in scripts/check.sh: `rg` over test code, which refuses an unmarked wall read.
  - Done when: `mise run check` passes, and it fails on a planted `assert!(t.elapsed() < …)`, which the step's test of the check shows. The CI abort at world.rs:968 can no longer fire before 60 s.
  - Suite time: unchanged, since guards don't fire on green runs.
- [ ] **3. The suite's proxies.**
  - Work: every **P** and **R** row in the inventory.
    - `assert_tick_budget` split into the suite's CPU half and the wall half. The wall half (`load_overruns`, `missed_ticks`) is kept as an assertion under `cfg!(not(debug_assertions))`, so the release `world.sh` on the reference machine still holds it until step 5.
    - `kbit_over_ticks` replaces the wall-windowed steady rates. Burst windows, `JOIN_LIMIT` and the other release limits stay release-only in the same way.
    - Waits on events replace the settle windows and the moment reads (DESIGN.md, "How a count stays deterministic"). That means the `connections_dropped` and stage-released counters, the large-block count, and allocation.rs's tick-counted spans.
    - The races: supervise.rs's FIFO, wait.rs's injected clock, terrain.rs, `leaving_while_answers_…`.
  - It can merge in two parts, server/tests then the rest.
  - Done when: the wall check passes with no unmarked reads. Three whole-suite runs on the build host under other sessions' load pass with no rerun. allocation.rs's `steady_ticks_…` drops from 10.8 s on CI.
  - Suite time: falls, from shorter tick-counted spans and the 2 s and 1.1 s sleeps gone.
- [ ] **4. `world` in check mode.**
  - Work:
    - `support::world` (the shared setup and its phases), and the one suite test `world` (or its two halves, per DESIGN.md) replacing the four eight-player suite tests, the two joins tests' wall halves, and the viewer's walk.
    - The ignored `scenario::world` in measure mode printing `figure` lines.
    - `players_limit` re-pointed at it (trials.json's `players` rung run).
  - The new test and the deletion of the tests it replaces land in the same commit, so the suite never carries both.
  - Done when:
    - CI is green;
    - world.rs's test-seconds fall from 138.9 (deb15, this design's run) and the test count falls, both shown by `suite-times` once step 6 lands, or by nextest's output before then;
    - the release `world.sh --ignored --exact scenario::world` prints every figure DESIGN.md lists, run on the build host as a smoke run.
- [ ] **5. The measured run.**
  - Work:
    - `scenarios` in bundle-run.sh and scripts/scenarios.sh;
    - `tools/harness/budgets.json`, with trials.json's budgets moved there and read by both;
    - `harness scenarios judge|record|compare` and the results store (owner question 1);
    - deleting the release-only wall assertions kept in step 3, now judged as figures;
    - retiring bench.sh from the run lists.
  - Done when: one `mise run deploy U-ZNOMEY6DKQTPHO2G scenarios` on the reference machine, judged, recorded, and compared with a second run, is in Evidence. The deploy's time is recorded there as the cost per merge.
  - Suite time: none (this runs outside the suite).
- [ ] **6. Growth visibility and the rule.**
  - Work:
    - nextest's JUnit output;
    - `harness suite-times`;
    - CI uploading and fetching junit and writing the job summary;
    - test.sh's local summary;
    - per owner question 2, dropping `CI_TEST_BUDGET_SECONDS` and `budget_hold` from the MORK_CI path;
    - AGENTS.md's "Adding a test" section and the overarching review's fifth item;
    - the unit review brief's line on new tests.
  - Done when: a dispatched CI run's summary shows the slowest tests, the added and removed tests and the change against main's run, and AGENTS.md states the rule.
- [ ] **7. Close-out.**
  - Work: a fresh review of the implementation, its Must and Should findings fixed; CI green; three whole-suite runs on the build host under other sessions' load passing with no rerun and within 120 s (criterion 5); the decision's refs pointing at the code.

## Risk to the suite budget while under way, and how main stays green

The suite sits at 119 to 122 s of 120 on CI, and at 97 s on deb15 at load about 2 (this design's run). The steps only remove time or leave it unchanged:
- Step 2 adds no time.
- Step 3 shortens spans.
- Step 4 replaces several tests with fewer in one commit.
- Steps 5 and 6 add nothing to the suite.

The one risk is step 4's story test becoming the critical path of the Rust step. It is held to 12 s on CI, and the split into two halves is planned if it runs over.

No budget goes unguarded between steps. The release limits stay asserted in the release `world.sh` from step 3 until step 5's measured run judges them as figures, and the debug suite never held them.

Main stays green because each step merges only after its dispatched CI run is green. Steps 2 and 3 also remove the known flakes before the larger change in step 4.

## Verification

| Criterion | Shown by |
|---|---|
| 1 | The decision recorded on main after the owner's acceptance (step 1) |
| 2 | DESIGN.md's inventory; the wall check in `mise run check` passing with no unmarked wall reads (steps 2 and 3) |
| 3 | One `scenarios` deploy on the reference machine, judged, recorded and compared, in Evidence (step 5) |
| 4 | A CI job summary with the slowest tests and the change against main; AGENTS.md's rule and the overarching review's item (step 6) |
| 5 | The fresh review's findings addressed; CI green; three loaded whole-suite runs on the build host in Evidence (step 7) |
