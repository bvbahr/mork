---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - agent (drive coder, opus)
created: 2026-12-09
success_criteria:
  - server/src/generation.rs#work times each job it builds (an answer or a load) through `thread_cpu::since` on the generation thread's CPU, not the wall clock; no wall reading is kept beside it, and a comment says why (the load's deadline is held by `load_overruns`)
  - 'A job whose CPU the system will not tell is left uncounted but visible: `ServerStats::world_jobs` counts every job built, `world_work` the ones timed, and the world scenario that judges `WORLD_WORK_P99_LIMIT` asserts the two counts equal'
  - 'Every line that reports or describes the generation work names its clock as thread CPU: `ServerStats`'' Display and docs, the scenarios'' printed lines (one helper, `generation_work`), `WORLD_WORK_P99_LIMIT`''s doc (which also says whether its value still fits a CPU reading) and `assert_tick_budget`''s doc; no line in code, scripts or docs still calls it wall time'
  - CI (ci.yml) green on task/generation-cpu
---

# task/generation-cpu

## Purpose
Time the server's generation jobs on the generation thread's CPU, as D-NBONQOCRU2UWE2FN has a thread's own work timed and the tick, the pumps and the core's workers already are, so `WORLD_WORK_P99_LIMIT` judges the code, not the scheduler of a loaded host.

## Scope
In: server/src/generation.rs#work, server/src/stats.rs (`world_jobs`, `world_work`, `record_work`, Display), server/tests/support/mod.rs (`generation_work`, `assert_tick_budget`'s doc), server/tests/world.rs (`WORLD_WORK_P99_LIMIT`, its count check, the printed lines).
Out: the limit's value (re-judged on the reference machine by B-34HS2RYG4D2XUCKU); records outside this unit (harvested).

## Context & constraints
- D-NBONQOCRU2UWE2FN: a thread's own work is timed on its CPU through `thread_cpu::since`; a span whose CPU the system will not tell is left uncounted, never counted on another clock.
- D-CBCY4M2MH23FPM7A: the tick is judged on the sim thread's CPU; the sim's own waits, the load's deadline among them, are held apart by `load_overruns` and `missed_ticks`.
- L-2F3F3OPZ7SQ2PKS6: a wall percentile beside the scenario's own clients measures the scheduler.
- task/pump-cpu: the pump's count is held to `MorkView::pumps`, the worker job's to worker-latency's: an instrument that went quiet fails the run.

### Origin
Promoted from backlog: B-V6UF4E36PVWV4WAG The server's generation work is timed on its thread's CPU

### Why
D-NBONQOCRU2UWE2FN times a thread's own work on its CPU, and task/pump-cpu moved the pump, actors' pump and worker jobs there. The server's generation work (`world_work`, server/src/generation.rs) is still timed on the wall clock, so WORLD_WORK_P99_LIMIT judges the scheduler on a loaded host, as PUMP_P99_LIMIT did before (L-2F3F3OPZ7SQ2PKS6).

### Notes
From task/pump-cpu's review. Time it on the generation thread's CPU through `thread_cpu::since`, with a wall reading beside only if the load deadline needs one; WORLD_WORK_P99_LIMIT follows; count what goes uncounted, as the pump now does.


## Next
Push, dispatch ci.yml on task/generation-cpu and record its run.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
