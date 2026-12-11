---
phase: execute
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
One measured `scenarios` run on the reference machine (`mise run deploy U-OA7MLCV5IOAJXYP6 scenarios`), its roof figures and verdict into Evidence.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Release run on the build host (gpc21), `build.sh linux --bundle` then `world.sh --ignored --exact scenario::world`: the test passed in 124 s with no check failed; void as a measurement (others 30.1 % of the CPU), as the build host's runs are. Roof figures, against world.burst's 8,000 and world.steady's 256 kbit/s: `roof.clean.burst` 561, `roof.lossy.burst` 460, `roof.clean.steady` 86, `roof.lossy.steady` 84; each roof phase's ticks within the each-phase budgets: tick CPU p95 847 and 831 µs (219 and 238 ticks), no load overrun or missed tick, generation work p99 120 and 139 µs. The clean link's client applied 8,193 deltas for 8,193 edits and fetched no column again; the client settled 3.05 s (clean) and 3.16 s (lossy) after the first voxel.
- The suite's roof tests in debug: both pass (clean burst 429, steady 85; lossy burst 436, steady 84 kbit/s; settled 3.04 and 3.20 s). Their checks still assert: with the clean link's delta check planted off by one, the test panicked naming `roof.clean: the client applied 8193 deltas for 8193 edits`; the tick budget is `Checks::tick_budget` over the server's run, as the crowd's and viewer's.
- `env -u MORK_OUT mise run check` passes (35 s of 60); `mise run test` passes, 811 Rust tests passed and 7 skipped, the suite 104 s of 120.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
