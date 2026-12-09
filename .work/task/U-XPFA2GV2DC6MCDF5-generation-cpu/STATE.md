---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - agent (drive coder, opus)
created: 2026-12-09
success_criteria:
  - server/src/generation.rs#work times each job it builds (an answer or a load) through `thread_cpu::since` on the generation thread's CPU, not the wall clock; no wall reading is kept beside it, and a comment says why (the load's deadline is held by `load_overruns`)
  - 'A job whose CPU the system will not tell is left uncounted but visible: `ServerStats::generation_jobs` counts every job built, `generation_work` the ones timed, and the world scenario that judges `GENERATION_WORK_P99_LIMIT` asserts the two counts equal'
  - 'Every line that reports or describes the generation work names its clock as thread CPU: `ServerStats`'' Display and docs, the scenarios'' printed lines (one helper, `generation_work`), `GENERATION_WORK_P99_LIMIT`''s doc (which also says whether its value still fits a CPU reading) and `assert_tick_budget`''s doc; no line in code, scripts or docs still calls it wall time'
  - CI (ci.yml) green on task/generation-cpu
---

# task/generation-cpu

## Purpose
Time the server's generation jobs on the generation thread's CPU, as D-NBONQOCRU2UWE2FN has a thread's own work timed and the tick, the pumps and the core's workers already are, so `GENERATION_WORK_P99_LIMIT` judges the code, not the scheduler of a loaded host.

## Scope
In: server/src/generation.rs#work, server/src/stats.rs (`generation_jobs`, `generation_work`, `record_work`, Display), server/tests/support/mod.rs (`generation_work`, `assert_tick_budget`'s doc), server/tests/world.rs (`GENERATION_WORK_P99_LIMIT`, its count check, the printed lines).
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
Review and merge (the lead's).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (CPU, no wall beside): 1930b7ce, server/src/generation.rs#work reads `thread_cpu::used` before a job and records `thread_cpu::since` after it, for answers and loads alike; its doc says no wall reading is kept because the load's deadline is held by the sim's `load_overruns`. `Instant` is gone from the file.
- Criterion 2 (uncounted visible): 1930b7ce, `Counters::record_work(Option<Duration>)` counts every job in `generation_jobs` and records the CPU when told, as `record_tick` does for the tick; server/tests/world.rs's `Scenario::finish` asserts `generation_work.count() == generation_jobs` beside the p99. Local run (rob1, `cargo test -p mork-server --test world clients_agree…clean_link`): `generation work [thread cpu] jobs 444 … 444 counted`, p99 1376..1391 us; `--lib` 59 passed.
- Criterion 3 (labels): 1930b7ce, `ServerStats` Display `generation work [thread cpu]: jobs N …`; one helper `support::generation_work` prints the four scenarios' lines (the term "off-tick work" is gone from code); `GENERATION_WORK_P99_LIMIT`'s doc names the clock, says its 8 ms value still fits (CPU never exceeds wall and leaves out the clients' waits) and that it is judged on Linux; `assert_tick_budget`'s doc says the limit holds the thread's CPU. `rg -n 'world.work|world_work|WORLD_WORK'` over code, scripts and docs leaves no wall wording; records that keep one are harvested below. After review (one term): the fields and the limit are `generation_jobs`, `generation_work` and `GENERATION_WORK_P99_LIMIT`, as the label, the helper and the module say; `rg -n 'world_jobs|world_work|WORLD_WORK|off-tick' server scripts docs` finds nothing.
- Criterion 4 (CI): run 48261760780 on 1930b7ce green (linux and windows); after the review's fixes and origin/main merged in, run 48263801211 on 5b4e7fa7 green.
- Reference machine: `mise run deploy generation-cpu world` (britkab2, i5-8250U, powersave, 0.2 % other load, not void; logs /home/agent1/scratch/mork/build/e18715b9f014/deploy/generation-cpu-1930b7ce99/world): 25 passed; generation work [thread cpu] p99 632..639 us (clean link, 444 jobs), 600..607 (lossy, 480), 992..999 (dig, 963), 736..743 (walk, 1268), 284..287 (view distance walk, 16881); every job counted.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-NBONQOCRU2UWE2FN, Consequences: make "(`mork_core_timing_info`, from `MorkTiming::clock`); The core's own work" a full stop ("…`MorkTiming::clock`). The core's own work"), and after "(task/pump-cpu)." add: "The server's generation threads time each job they build, an answer or a load, the same way (`generation_work`), counted against the jobs built (`generation_jobs`); no wall reading is kept beside it, as a load's deadline is held by the sim's `load_overruns` (task/generation-cpu)." and add `server/src/generation.rs#work` to its refs.
- [x] backlog: B-ZD6EKICRGMLAYAMH, Why: replace "Off-tick work p99 stays under 0.7 ms on rob1, so it is cheap today" with "Generation work, on the generation thread's CPU, stays at or under 1 ms p99 on the reference machine (task/generation-cpu: 0.28 to 1.0 ms across the world scenarios, one run each), so it is cheap today": the old figure was wall time on rob1 and the term is gone from the code.
- [x] backlog: B-VTWF4XKQMEQLSVV6, Notes: replace "tick and off-tick distributions" with "tick and generation work distributions".
- [x] backlog: B-34HS2RYG4D2XUCKU note: "The generation work figures (`generation_work`, formerly `world_work`) are thread CPU from task/generation-cpu on; earlier ones were wall and do not compare. GENERATION_WORK_P99_LIMIT's 8 ms was set on wall time and is re-judged here; the first reference machine run read p99 0.28 to 1.0 ms across the world scenarios."
- [x] perf: a job now makes two system calls for its thread's CPU clock (`clock_gettime(CLOCK_THREAD_CPUTIME_ID)`, which the vDSO does not serve as it does `Instant`'s clock) and one more atomic add; not measured apart, and small against jobs of 0.3 to 1 ms. Done: the generation work is judged on its CPU, every job counted; on the reference machine its p99 is 0.28 to 1.0 ms across the world scenarios against GENERATION_WORK_P99_LIMIT's 8 ms, so the limit holds with eightfold room and is left for B-34HS2RYG4D2XUCKU to re-judge. Gaps: the generation threads' waits for a CPU and for the slot locks are now seen only through `load_overruns` and the answers' delivery, as intended.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: D-NBON amended with ref, B-ZD6E, B-VTWF and B-34HS updated. perf: two clock_gettime(CLOCK_THREAD_CPUTIME_ID) calls and one atomic add per job; generation work p99 0.28 to 1.0 ms on the reference machine against the 8 ms limit
- 2026-12-09 phase execute → finalize
