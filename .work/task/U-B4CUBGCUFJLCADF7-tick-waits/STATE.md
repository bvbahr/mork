---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - every scenario that holds the tick budget (server/tests/support assert_tick_budget's callers) also holds load_overruns to zero, or names why it cannot and what bounds it instead
  - the decision that carries the tick budget (D-CBCY4M2MH23FPM7A) says the waits are bounded by load_overruns, with refs to the code
  - CI (linux, windows) is green
---

# task/tick-waits

## Purpose
The owner's call (overarching-4 sheet, tick-wait-bound = judge-overruns): the tick budget is judged on the sim thread's CPU time, so the sim's own waits (an unbuilt chunk, the desk's lock) are bounded only by load_overruns and missed_ticks; the budget scenarios hold load_overruns to zero.

## Scope
In: server/tests/support/mod.rs#assert_tick_budget holds `load_overruns` and `missed_ticks` to zero beside the CPU budget, for all ten callers (server/tests/world.rs nine, server/tests/scenarios/link.rs one); the nine per-test `missed_ticks` asserts fold into it; D-CBCY4M2MH23FPM7A's Consequences and refs; tick-cpu's S3 harvest line ticked as done here.
Out: changing the sim's waits themselves, or the content's load rate (B-2FX4KSGVN4YCPKWC); a rob1 measurement.

## Context & constraints
- Every caller judged: none deliberately outruns loading, so zero is the bound for all; no named exception. Zero overruns holds by throughput: 6 loads a tick on 2 generation threads (content/local/server.libsonnet) against a 2-period deadline (66 ms at 30 Hz), with a chunk's generation held to WORLD_WORK_P99_LIMIT (8 ms p99 release) by the world scenario (D-EPAZAW7B2F6GAWUE: a higher load rate makes overruns likelier). Loads go before answers (server/src/generation.rs, Queue::push), but a build already running is not preempted, so a load can wait one answer's build. The load rate itself is not settled: B-2FX4KSGVN4YCPKWC's sweep is open. The walkers' `held_walking == 0` is a separate claim, that the rate keeps ahead of diverging walkers.
- `load_overruns == 0` is a new wall-time bound (a wall deadline, on threads sharing cores with the scenario's clients); noted on B-LCRKFUSRH743OFQ5 and in the decision.
- `missed_ticks` was already held to zero by all nine world.rs callers, by hand after the helper; link.rs did not hold it. It still holds, and now lives in the helper.
- The desk's lock: the sim's `Desk::take` is a try_lock and never waits; its `reply` waits only on callers' queue pushes. No judged counter sees a shorter wait: `missed_ticks` counts only a tick that ends a whole period past due (server/src/sim.rs, Clock::end), about 66 ms at 30 Hz; lateness and busy_wall see it, reported only. So a desk wait is held under that threshold, short by construction.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Finalize: the criteria hold (Evidence).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: commit 66adf5e. assert_tick_budget asserts `load_overruns == 0` and `missed_ticks == 0`; its ten callers (world.rs nine, scenarios/link.rs one) all take it, and none needs another bound (Context).
- Criterion 2: D-CBCY4M2MH23FPM7A's Consequences say the waits are held by `load_overruns` and `missed_ticks` in the budget helper, citing the owner's call; refs gain server/src/residency.rs#wait_built beside the helper and ServerStats. `dev-proc check` ok.
- Criterion 3: CI run 48165987087 green, linux (check and the suite, the ten scenarios included) and windows (the cross-build): no scenario had a load overrun or a missed tick on the runner. After the review's wording fixes and the merge of origin/main, run 48169022598 green again on linux and windows. On the merge of main at b3cb1ff (24a0ebe), run 48174267451 green on linux and windows; the helper keeps its ten callers and the only load_overruns and missed_ticks asserts.
- Merged to main after the Fable review's fixes; CI 48174267451 green on the merged result (linux 9m46s, windows 2m37s).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 assert_tick_budget holds load_overruns and missed_ticks to zero; D-CBCY4M2MH23FPM7A amended
- 2026-12-08 CI green on linux and windows (run 48165987087)
- 2026-12-08 review (Fable) wording fixes: the desk wait's real bound, why zero overruns holds, the new wall-time bound noted on B-LCRKFUSRH743OFQ5; ServerStats' report gap noted on B-2FX4KSGVN4YCPKWC
- 2026-12-08 merged origin/main (tick-cpu's STATE takes main's deletion); CI green (run 48169022598)
- 2026-12-08 merged origin/main at b3cb1ff; CI green (run 48174267451)
- 2026-12-08 phase execute → finalize
