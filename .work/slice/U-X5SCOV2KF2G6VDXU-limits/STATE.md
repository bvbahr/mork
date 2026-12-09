---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'A design the owner approves: the fixtures, the dimensions each ramps, the KPIs and their one report format, how a run is packaged so the owner can run it on any machine, and how it reuses frames.sh, crowd.sh, bench.sh, bundle.sh and tools/harness through scripts/env.sh#harness rather than adding a second way'
  - The fixtures run from a bundle on the reference machine (mise run deploy) and on a machine the owner runs by hand, each producing the report with its stamp (D-RD4M4XKIL3AKTVZI)
  - A first report from the reference machine and one from the owner's machine, side by side
---

# slice/limits

## Purpose
Owner, 2026-12-09: fixtures that test mork's limits, run on the reference machine and on the owner's own machine, measuring every KPI: frame time, fps, p50/p95/p99, tick time, load, memory, bandwidth. Here a fixture is a **trial** (DESIGN.md, Terms): it steps one dimension through its declared **rungs** until a budget breaks, so the result is where the limit is on that machine, not only pass or fail. The slice ships three trials: actors drawn, view distance, players seated.

## Scope
In: the actors, view and players trials, each stepping one dimension until a D-CBCY4M2MH23FPM7A budget breaks; the steady window, p95 and the `window:` line in the client and core; the void verdict in every frame run that measures (budget_run_measures) and in world.sh (B-AHDLGENGYCIIONZC); one report (JSON and a Markdown table, side by side by `compare`); packaging as bundle-run entries for deploy and as an archive the owner runs by hand on Linux; the display detected into the render path (DESIGN.md).
Out: an edits trial and a UI script trial (Harvest; owner call C5); the trials' software checks in CI (Harvest); Windows (C4); new budgets (none set here; the GPU and memory ones wait on the owner's deferred call (D-I3IQ65MTM54VNXKW)); the standing frame scenario's own window.

Plan: the trial instruments are merged; after task/harness-language's step 1, task/trial-driver in the harness crate.

## Context & constraints
- Uses deploy's locks and the `power` stamp part (task/reference-machine, merged). The reference machine draws on agent1's own X11 session on :0, compositor off (MORK_DEPLOY_ENV=MORK_DISPLAY=:0).
- Two units in sequence: task/trial-instruments merges before harness-language step 1 starts (it touches frames.sh, env.sh and bundle-run.sh, which step 1 waits on); task/trial-driver, harness code, goes in harness-language's crate after step 1.
- Measurement rules reused, not re-implemented: the harness's stamp, `verdict::quiet`, `verdict::powersave`, `lock::measured` and `wait::wait_quiet`, reached through `scripts/env.sh#harness` and `scripts/budget.sh`'s measurement gate, together with `frames_run`'s gates; each number has one home (DESIGN.md, One home per number).


## Next

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog (perf): an edits trial: builds a second shown, the windowed client building in its own view at rungs of whole server ticks between builds (break and place every 15, 8, 4, 2, 1 ticks, the last one build a tick, the most one client may ask; the server's desk cap bounds the rest, D-6SOY4R5SXJMLFWWL); judged on the frame's budgets, edit-shown, mesh-job and terrain-upload p99 reported; the server's whole-run tick reported, not judged. Reuses dig.sh with its rates as arguments and the trial driver
- [ ] backlog: the trials' software checks in CI's Scenarios step: each drawn trial's first rung under llvmpipe and players' first rung headless, after B-ZMJ5UBTQ43G7MLIE's frame run joins that step, so a broken trial shows before a deploy; never a limit
- [x] backlog: note on B-RETNLXFQNLMZ63M3 that its "count included" is declined: the crowd's framing, kind and default count move into the `trial-actors` content set, and the count stays a run argument (`--actors`), as it drives the client's own measuring load, not the game's
- [ ] backlog (perf): the standing frame scenario reads its figures over a measured window, as the trials do; it moves every baseline, so it is its own change

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 DESIGN.md: four fixtures over today's step runs, the steady window, one report, the bundle by deploy and by hand; six owner calls
- 2026-12-09 DESIGN.md revised after the lead's Fable review: trials and rungs for fixtures and steps; three trials (edits and CI checks to Harvest); two units, the instruments before harness-language step 1; the void verdict in the rung run; players a fresh process a rung, host-bound apart; one home per number; the window ends the visit; verdict states breaks-at-floor and capped-memory; the display settled
- 2026-12-09 owner (sheet limits/limits.ask.json): words=trial-rung, when=split, composited=lower-bound (and every stamp records whether a compositor runs; the owner's machine runs none, as far as they know), rules-elsewhere=measured-only, windows=linux-first, ui-trial=defer, return=scp. The owner also wants to watch a trial run and say whether it feels OK: a trial on the owner's machine is watched in its window, and the report keeps a line for the owner's feel per trial.
- 2026-12-09 overarching review 10: the players trial's text follows the scenario (walkers and one viewer at the centre, seats raised to the rung, CPU attributed as the process clock allows); the scenario was right, the design text the lead's
- 2026-12-09 owner (review-9, view-rungs): raise MAX_SLOTS to 65,536 inside the limits slice (reaches 256 m). The owner's comment: a powerful machine should not be limited by a low hard cap; the view cap is a soft one, set from an in-vitro measurement and a heuristic, not a fixed low number (D-CBCY)
- 2026-12-09 owner (review-9, stamp-importance): D-RD4M4XKIL3AKTVZI is ranked structural
