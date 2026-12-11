# Overarching review 35 (2026-12-11), range 118c53ba..49fa6f2b

Scope: task/night-tune (92c72a4f) and its close, fix/review-34, slice/perf-hud's review-34 items (b15ecdd0), slice/test-shape step 5 (924985e1) and step 6 (93a02b26), and the records around them. Read-only: nothing built, run or measured; no git. All six cornerstones, PILLARS.md and review 34's report were read.

**Findings: 0 Must, 7 Should, 5 Nit.**

## Findings

### 1. Should — Step 6 is on main, and six decisions still describe the state before it
- **Check:** 1 and 2; PILLARS Zero drift.
- **Evidence and wrong side (the records, each):**
  - `D-CBCY4M2MH23FPM7A:32`: "until its step 6 the server's figures come from `bench` and the `world` tests' release limits". Both are gone.
  - `D-CBCY4M2MH23FPM7A:38`: "every scenario that holds the tick budget holds them apart, in the same helper (`assert_tick_budget`) … held to none by `load_overruns` … `missed_ticks`", and "until then `assert_tick_budget` asserts them". `server/tests/support/mod.rs:1200-1218` now holds only the CPU p99 to the tick's period.
  - `D-RST3TMLDWCF77PJZ:23`: "past the windows `.config/wall-windows.txt` lists … its '4a, then 6' entries". `.config/wall-windows.txt:1` says none.
  - `D-XZPKTZAKR3B25SHE:26`, `:42`, `:45`: the step cues and "lists the wall windows that still stand meanwhile".
  - `D-XZPKTZAKR3B25SHE` Decision: "coarse debug limits". `support/mod.rs:1105-1112` and `world.rs:53-59` say "in any build".
  - `D-N7G7P7MV55V2NHX2:23`: "the results store slice/test-shape's step 6 makes".
  - D-NQZOY45L24TQMRQ7 and D-4DCUEZRCVRYPM5K4 carry the same cues (test-shape `PLAN.md` step 7 lists them; I did not re-read their sentences).
- PLAN step 7 says these go "once step 6 has landed", edited by the lead on main. Step 6's code has landed; the slice's close waits on the reference machine and the owner, so "at close" leaves main wrong meanwhile (review 34's finding 4 again).
- **Disposition:** fix directly on main, now. The branch reports each sentence as it becomes; D-CBCY:38's first sentence and D-XZPK's "debug" join that list.

### 2. Should — Step 5's and 6's lines "for the lead to apply on main" are not applied
- **Check:** 1 and 2.
- **Evidence and wrong side (the records, each):**
  - `D-XZPKTZAKR3B25SHE` refs lack `server/tests/support/world.rs`, `scripts/scenarios.sh` and `tools/harness/src/scenarios/mod.rs` (test-shape `STATE.md` Harvest, three unticked lines). `.config/test-targets.txt`, which the decision's "pinned time target" rests on, is not a ref either.
  - B-6CKU3HWAWI3IKXAE is still open with "nothing today gathers the evidence"; `tools/harness/src/scenarios/store.rs#headroom` does. Harvest: "close it at the merge".
  - B-C3LCB4HC637CIQQK is still open; Harvest: "Close it at step 6".
  - B-5MJ655G37MPYXPNP carries no note that its figure is now `desk.full_tick.cpu`.
  - bench is retired, and these still cite it: `D-V5L3RY3OGNJDL3DT:28`, `D-4YGMDV6C6WHJW46H:35` ("run, frame, shot and bench"), `B-QCG4VN2KZZ4TX5TD:9`, `:12` (`bench.sh`), `B-TFJJWMMNKLCORSTS:8`, `B-HJKT3FBRVACT5PKE:11`, limits `STATE.md:9` and `DESIGN.md:9`, night `PLAN.md:179`.
- **Disposition:** fix directly on main; tick the Harvest lines on the branch. The limits and night lines go to their branches.

### 3. Should — Comments that steps 5 and 6 made false
- **Check:** 4; Zero drift.
- **Evidence and wrong side (the comments, each):**
  - `scripts/world.sh:2-3`, `:10`: "the budgets they assert are the release ones" and "the figures they judge". No release-only assertion is left (`review-step6-verify.md`, S6), so a `deploy <unit> world` judges nothing, and its header says the opposite.
  - `server/tests/world.rs:4-5`: figures "asserted against the budgets (D-CBCY4M2MH23FPM7A)". Rates are printed only, and the tick is held to its period.
  - `server/tests/scenarios/terrain.rs:2-3`: points at `server/tests/world.rs`, `drawn`. That module went in step 5; the figure is `viewer.edit_drawn.frames`.
  - `tools/harness/src/trial/plan.rs` (`Judged::Scenario`, about :159-163): "with the constants its scenario already holds, so no server number has a second home here". The players trial now reads `trials.json` (`support/mod.rs:1114-1136`).
  - `scripts/wall-check.sh:26`: "until the step of slice/test-shape that removes it" (review 34's finding 11, still open; the list is empty now).
- **Disposition:** to the branch, in its next commit; `world.sh`'s header first.

### 4. Should — `trials.json` holds budgets that the decision it cites does not state
- **Check:** 1; AGENTS.md "budget changes stay the owner's".
- **Evidence:** `tools/harness/trials.json`: `world.generation` (8,000 µs, ref D-CBCY); `world.steady` holding `stand.busiest`; `world.edit_drawn` (4 frames, ref D-RST3). `D-CBCY4M2MH23FPM7A` Decision has no generation budget. `D-RST3TMLDWCF77PJZ:26` gives "4 frames" only as an example. `server/tests/world.rs:56-57` already calls `world.generation` "the budget itself". test-shape `STATE.md` Harvest: "the owner confirms them with the first runs".
- **Wrong side:** the records, which are missing: main judges by numbers no decision sets. The numbers are the suite's former release bounds, so nothing was loosened.
- **Disposition:** owner call, already on `drive-calls/2026-12-11-scenario-budgets`. After the ruling D-CBCY states each one, and `trials.json`'s refs point at the sentence that does.

### 5. Should — Nothing judges a budget on main until the first anchored run, and AGENTS.md reads as if it ran
- **Check:** 4 and 1 (D-CBCY: "Each is measured on the reference machine by … the world scenario").
- **Evidence:** test-shape `STATE.md` Next (no run on the reference machine, no anchor, no store in host config, timer not installed) and Harvest perf line ("nothing is measured yet"); `PLAN.md` step 6 unticked; AGENTS.md Drive, measured scenarios ("the build host's `mork-scenarios.timer` … runs main daily"); `scripts/scenarios-store.sh:27-30` (no store: "nothing is kept", exit 0).
- **Wrong side:** the practice, for now. The code and AGENTS.md agree with each other, and the verify judged the merge safe, since the removed bounds never ran in CI. But bench is gone, a release `world` run asserts nothing, and no `scenarios` run exists, so the next units' perf lines have nothing to cite.
- The project unit's merge line says only "Budget calls on …"; the gap is recorded in the slice alone.
- **Disposition:** the lead takes step 6's Done-when next: store config, two runs, pin, timer. Until then, one line on the project unit says the daily run is not yet running. No AGENTS.md change if the runs land before the next review.

### 6. Should — Step 6 merged with no CI run on record
- **Check:** 4; AGENTS.md Drive (ci, integrate); test-shape `PLAN.md` ("each step … is proved by a dispatched CI run").
- **Evidence:**
  - test-shape `STATE.md` Evidence, step 6: only build-host runs ("The check and suite results are the Log's line of this date").
  - Project `STATE.md`, the step 6 merge line: "check 34 s, suite 88 s", no run id.
  - `review-step6.md` mentions no CI run or test times, though AGENTS.md says a unit review's brief carries them.
  - The step 5 and night-tune merge lines cite none either, but their slices do (48671175029, 48661884470).
  - No "main green at" line since 8efc4998.
- **Wrong side:** the records, or the merge if no run existed; I cannot tell which. This is review 34's finding 3 again.
- **Disposition:** fix directly: the lead adds the run ids, or dispatches CI on main at 49fa6f2b and logs it. That run also proves the "Test times against main" step was read for step 6.

### 7. Should — "scenarios" now names four things, and "the world scenario(s)" two
- **Check:** 3.
- **Evidence:**
  - "scenarios" is:
    - the suite's test binary (`server/tests/scenarios/`, 51 ledger keys `scenarios::…`);
    - CI's drawn "Scenarios" step (`.github/workflows/ci.yml:136`);
    - the measured run (`scripts/scenarios.sh`, `harness scenarios`, `MORK_SCENARIOS_*`, `trials.json` "scenarios");
    - AGENTS.md's "shared scenario".
  - "The world scenarios" is every test of `world.rs` run through `world.sh` (`scripts/world.sh:2`, `scripts/build.sh:12`, `world.rs:1`, `:1037`; `plan.rs:27` calls `players_limit` "the world scenario").
  - "The world scenario" is `scenario::world` alone (`plan.rs:63`, `scenarios/mod.rs`, `scripts/scenarios.sh:2`).
- **Wrong side:** the names. Step 6 took a word three things already shared.
- **Disposition:** backlog: a note on B-BCBM5NPZW5TPH7GH. Cheapest is "the measured scenarios" kept everywhere for the run, and `world.sh`'s tests called "the world tests".

### 8. Nit — AGENTS.md's Drive copies counts the harness owns, and "keeps every run" is not exact
- **Check:** 4; Zero drift.
- **Evidence:** AGENTS.md ("the last five", "at most 4 runs a day"); `store.rs` (`BASELINE_RUNS`, `DAILY_CAP`); D-XZPK ("at most four", the owner's answer, fine there). `scripts/scenarios-store.sh:46-49` and `scripts/deploy.sh:183-187`: a run that passed unjudged is not kept, nor is one that is not void and whose logs hold no complete stamp.
- **Disposition:** fix directly: cue the constants by symbol; "keeps every judged or void run".

### 9. Nit — Two backlog items from night-tune's close have "TODO" Notes
- **Check:** 2.
- **Evidence:** `B-FTZBBZF4TODASCPB:13`, `B-DO4C37PNOMGWN74Z:11`.
- **Disposition:** fix directly.

### 10. Nit — slice/night's STATE does not show where the slice is
- **Check:** 4.
- **Evidence:** night `STATE.md`: Next is empty; Evidence and Log have no line for task/hand (PLAN step 4, ticked) or for step 5's start, which only the project log records ("task/check d5154be4 … merge waits on the owner").
- **Wrong side:** the record. I did not read task/check's own unit, which lives on its branch.
- **Disposition:** to the branch that merges step 5: a hand line in Evidence and a Next.

### 11. Nit — No measured suite run accompanies this review
- **Check:** 4; PILLARS "The cycle stays lean".
- **Evidence:** the brief carries none; the last one is review 34's (76 s of 120).
- **Disposition:** the lead runs `mise run test --measured` and logs it, as for review 34.

### 12. Nit — perf-hud's profile-heap exception is still only a Harvest line
- **Check:** 1, against cornerstone D-PSG42SGCEEZ762OS.
- **Evidence:** perf-hud `STATE.md` Harvest ("a profile capture … on mork's own Rust heap"), unticked. D-VJ4AJBXXRDPTBKNA and D-PSG name no such exception. The slice stays open for the owner's play profile.
- **Disposition:** the lead records it as a decision now, not at close, since the code is on main.

## Check 5: the suite against the rule
- **Times** (`suite-times.md`): 811 tests against 795 (+16); 194.0 test-seconds against 218.6 (−24.7). Crowd is 21.1 s of its 42.0 target, viewer 8.3 s of 19.8. No test is named past 1.2 × main's median.
- **Added tests:** all 16 are the harness's module tests at 0.0-0.1 s, with no server, as item 1 asks.
- **Ledger** (`servers.diff`): nine keys went, three were renamed in place, four were gained. Each reason holds:
  - `world::frame_boundary::bench`: review 34's fix. The reason is true of the code; B-HPWGQWYN4SA26DNH tracks the hole.
  - `world::crowd` and `world::scenario::world`: they are the shared scenario.
  - `world::viewer`: a sibling on the same setup, as D-XZPK's Decision allows, with L-2F3F3OPZ7SQ2PKS6 and CI's 32 s join as grounds.
- No new test could have been a phase of `support::world`.

## Still open from earlier reviews
- **Review 33, finding 7:** B-THWL2U7EGBVZKMYO. D-CBCY and several backlog items still name the machine.
- **Review 34, finding 11:** `wall-check.sh`'s cue (finding 3 here).

## Holding
- **Review 34's fixes landed:**
  - the bench is listed and capi's exemption is in `servers.txt`'s header;
  - `suite-times.sh` takes `GH_REPO` and the comparison reads;
  - the three merge lines carry run ids and the stated count form;
  - D-XZPK has the step 3, 4a and 4b refs;
  - the reviews sit beside both slices;
  - the measured run is logged;
  - `figures-off` is the only set name left.
- **Cornerstones:**
  - Static allocation: the range adds no pool. Night-tune's blend shipped in the shader with no block growth (D-POPK6KKQKG2YHS3Z). `scenario::world` reads the network's live bytes as a figure.
  - Determinism: the sky floor mixes as integers (`core/src/world/day.rs:162`); no worldgen change.
  - Server authority: the floor is shared content on the server's clock; the picture's exponent is the client's.
  - Mods: `sky_floor` is typed, bounded at load (`core/src/content/time/validate.rs:31`) and in a pack.
  - Platform: `sky_floor`, `mork.day-cycle` and the harness's names are game-neutral.
  - C and Rust: the floor crosses as `floor_thousandths`, and `core/src/world/mesh.rs:511-513` holds `sky.c`'s two lines to it.
- **Night-tune's records agree:** milestone criterion 7, night criterion 2, D-DN5S's fourth bullet, D-XYRA and `content/packs/mork.day-cycle.libsonnet:11`.
- **Budgets have one file:** `trials.json`. The server's tests read it with `include_str!`, and `bundle.sh:61` ships it.
- **The daily rule matches its docs:** D-XZPK and AGENTS.md agree with `store.rs` on the order of what is owed, the cap and the skip by exclusion.
- **Wall windows:** `.config/wall-windows.txt` is empty, and no `debug_assertions` branch is left under `server/tests`.
- **Removed tests:** no code names one, outside closed units' logs.

## Not checked
- Anything compiling or passing; whether main's CI ran at any merge; the host's config, store and timer.
- `server/tests/support/world.rs` beyond its doc lines; `store.rs` past line 1102.
- `scripts/test.sh`, `suite-times.sh` and `.config/nextest.toml` beyond greps; `ci.yml`'s steps.
- test-shape `DESIGN.md`; night and perf-hud `DESIGN.md` and `PLAN.md` beyond greps.
- slice/limits and slice/avatar; task/step-ease and task/suite-stamp.
- D-NQZO's and D-4DCU's sentences; decisions other than the cornerstones and those named.
- `dev-proc check`; the dert shelf's sheets.

## Calls for the owner
No new sheet. Two questions already out on `drive-calls/2026-12-11-scenario-budgets` gate findings here:
- **Budgets added by step 6 (finding 4):** `world.generation` at 8 ms and `stand.busiest` at 256 kbit/s. I would confirm both as set: they are the suite's old release bounds, and the first runs' headroom then says whether to move them. D-CBCY must state them either way.
- **The roof's rates (test-shape PLAN, risks):** no measured run judges them. The gap stands until the owner rules whether `scenario::world` gains a roof phase.
