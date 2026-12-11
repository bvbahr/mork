---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The measured scenario has a roof phase whose four rates are judged against their budgets in trials.json, and a release run of it passes on the build host
  - One measured scenarios run on the reference machine judges the roof phase, its figures in Evidence
  - The roof tests still assert the tick budget and delta counts; mise run check and mise run test pass
---

# task/roof-phase

## Purpose
Give the roof's four rates (world.roof clean and lossy, burst and steady) a judge: a roof phase in the measured scenario, with its own world, settle and lossy link, judged against trials.json's budgets in the daily run. The owner's add-phase answer on the 2026-12-11-scenario-budgets sheet.

## Scope
In: `world::roof` becomes a phase in the shared world's shape (`lay_and_lift` says its checks through `support::world::Checks`), run by its two suite tests and, after the shared world's server stops, by `scenario::world` once a link (`roof.clean`, `roof.lossy`), each on a server of its own and measured as the shared world's phases are (`<phase>.ticks` and the each-phase tick, overrun, missed-tick and generation figures). Its rates are named by the phase, `roof.<link>.burst` and `.steady` (they were `world.roof.<link>.*`, which only the suite printed), and trials.json's `world.burst` and `world.steady` hold them.
Out: the slice's PLAN and DESIGN lines that call the roof's rates unjudged (the lead's, on main); new budgets, as the roof's limits are the ones D-CBCY4M2MH23FPM7A already gives a burst and a steady stream.

## Context & constraints
Another branch edits D-CBCY4M2MH23FPM7A and trials.json for world.generation, stand.busiest and the desk's tick: this branch's trials.json change is the four roof figures in `world.steady` and `world.burst` only. The suite's roof tests keep their tick budget (`Checks::tick_budget`) and the clean link's delta counts, now asserted through `Checks::assert_all`. The measured scenario asserts nothing it measures: a failed roof check breaks its instrument, as any phase's does.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The criteria hold for the roof (Evidence); the lead's review, then finalize. The judged run failed on the shared world's join, which this branch does not touch, and a whole `scenarios` run breaks on frame-unsynced's `resident` (Harvest), so neither run passed as a whole.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Release run on the build host (gpc21), `build.sh linux --bundle` then `world.sh --ignored --exact scenario::world`: the test passed in 124 s with no check failed; void as a measurement (others 30.1 % of the CPU), as the build host's runs are. Roof figures, against world.burst's 8,000 and world.steady's 256 kbit/s: `roof.clean.burst` 561, `roof.lossy.burst` 460, `roof.clean.steady` 86, `roof.lossy.steady` 84; each roof phase's ticks within the each-phase budgets: tick CPU p95 847 and 831 µs (219 and 238 ticks), no load overrun or missed tick, generation work p99 120 and 139 µs. The clean link's client applied 8,193 deltas for 8,193 edits and fetched no column again; the client settled 3.05 s (clean) and 3.16 s (lossy) after the first voxel.
- The suite's roof tests in debug: both pass (clean burst 429, steady 85; lossy burst 436, steady 84 kbit/s; settled 3.04 and 3.20 s). Their checks still assert: with the clean link's delta check planted off by one, the test panicked naming `roof.clean: the client applied 8193 deltas for 8193 edits`; the tick budget is `Checks::tick_budget` over the server's run, as the crowd's and viewer's.
- `env -u MORK_OUT mise run check` passes (35 s of 60); `mise run test` passes, 811 Rust tests passed and 7 skipped, the suite 104 s of 120.
- The review's fixes (no Must): `mise run test` passes, 811 passed and 7 skipped, the server ledger holding servers.txt, the suite 121 s of 120 under a host load of 30 to 45 (its time is judged only on a measured run); `env -u MORK_OUT mise run check` passes, 47 s of 60 (a first try at load 45 passed every step and took 68 s). The harness's scenario tests pass with a two-part phase, `roof.clean`, held under each_phase.
- Reference machine, at 253be133 (clean, release bundle, powersave, on AC):
  - `mise run deploy U-OA7MLCV5IOAJXYP6 scenarios`: every part valid (others 0.4 %, 0.8 % and 1.2 % of the CPU), and the world part's roof figures the same as below (clean burst 606, steady 86; lossy burst 481, steady 84 kbit/s; tick CPU p95 4,735 and 4,415 µs; no overrun or missed tick). The judge broke on another part before any verdict: `frame-unsynced's logs give no resident`, as the whole-visit client prints no `window:` line, which the `resident` KPI is read from. Stored as broken, 20261211T074749Z-scenarios; the other worker's two runs at dbf2cd9a broke alike (20261211T073327Z, 20261211T074106Z).
  - So the roof was judged by `mise run deploy U-OA7MLCV5IOAJXYP6 scenario-world`, the smallest run that holds it: valid (others 0.0 % of the CPU over the run, 0.6 % before it), judged, report.json in `$MORK_OUT/deploy/U-OA7MLCV5IOAJXYP6-253be13385/scenario-world/run/`. The roof's figures held: world.burst `roof.clean.burst` 608 and `roof.lossy.burst` 452 of 8,000 kbit/s; world.steady `roof.clean.steady` 85 and `roof.lossy.steady` 84 of 256 kbit/s; world.tick `roof.clean.tick.cpu.p95` 4,863 and `roof.lossy` 4,479 µs of 8,000 (224 and 247 ticks); world.load_overruns and world.missed_ticks 0 in both; world.generation 695 and 887 µs of 8,000. The run failed on one figure outside the roof: `join`, `viewer.join_to_playable` 5.39 s over 5 s, which the shared world's viewer gives before the roof's servers start; the other worker's runs at dbf2cd9a read 5.38 and 5.43 s there too.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: done, the roof's four rates and its ticks judged in the measured world scenario on the reference machine, all within budget (burst 452 to 608 of 8,000, steady 84 to 86 of 256 kbit/s). Gap: the roof's tick CPU p95 is 4.5 to 4.9 ms of the 8 ms budget there, under the laying desk's doubled edits a tick (`support::LAYING_DESK_FACTOR`), the most of any phase but the desk's own (7.1 ms); watched by the daily run, no backlog item, as it holds.
- [x] backlog: `scenarios` cannot be judged on main: `frame-unsynced`'s `resident` (and `gpu-memory`) are read from the client's `window:` line (tools/harness/src/trial/logs.rs, `Kpi::Resident`), which a whole-visit frame-unsynced run does not print; every whole run so far broke there (20261211T073327Z, 074106Z, 074749Z). A defect on main from test-shape's step 6 (the review's "frame-unsynced judges resident, gpu-memory"); the lead's to file or fix. → being fixed on slice/test-shape's step 6 branch (U-ZNOMEY6DKQTPHO2G)
- [x] backlog: `join` breaks on the reference machine, `viewer.join_to_playable` 5.38 to 5.51 s against 5 s in all four world runs today (this branch's two, the other worker's two), the viewer joining among the seven-player crowd; the owner's call whether the scenario's join or the budget is wrong (D-CBCY4M2MH23FPM7A says a slice that finds a join number wrong proposes a change). → asked of the owner on drive-calls/2026-12-11-scenario-breaches (join), held on slice/test-shape
- [x] backlog: `roof.<link>.burst` is the mean rate over the roof's settle (its bytes over the 3 s until the client settled), held to the 8,000 kbit/s burst ceiling with 13 to 17 times headroom, so the budget would catch only a gross regression; and as one sample a run, compared at 10 % in the store (`compared_as`, kbit/s), it may flag noise between runs. Whether it should be a peak over windows, as the crowd's and the viewer's bursts are, or compared looser, is open. → B-JSKIPV35F4COEEVF
- [x] decision: the roof's figures are named by its phase (`roof.<link>.burst`, `.steady`), as every scenario figure is (`<phase>.<figure>`), not `world.roof.<link>.*`; the slice's PLAN (risks) and STATE (Harvest) name the old ones and call the rates unjudged, the lead's to update on main. → a naming convention the code already keeps, no record; the slice's names updated by its step 6 worker

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 253be133: the roof a phase of `scenario::world` and of its suite tests; trials.json's world.burst and world.steady hold its four rates
- 2026-12-11 measured on the reference machine: `scenarios` broke on frame-unsynced's resident (not the roof's); `scenario-world` judged the roof within every budget, the run failed on the shared world's join
- 2026-12-11 the review's fixes: `roof::World` owns its server and its `Link`, which names its phase; servers.txt's reason for `scenario::world`, scenarios.sh's and support::world's headers name the roof's worlds; the harness test holds a two-part phase
- 2026-12-11 merged c26fbc9b after pi review (0 Must, 2 Should, 5 Nit, all fixed at 04ed0ed6); criterion 2 met in substance: the reference machine's scenario-world run judged the roof in budget, its verdict failed on join only (owner's sheet); check passed every step, 90 s of 60 at load 40; test green
- 2026-12-11 phase execute → finalize
