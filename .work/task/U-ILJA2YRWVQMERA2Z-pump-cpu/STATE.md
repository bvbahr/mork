---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - agent (drive coder, opus)
created: 2026-12-09
success_criteria:
  - 'capi/src/state.rs#pump and #pump_actors record the API thread''s CPU (core/src/thread_cpu.rs), not the wall clock, and `MorkTiming::clock` names `thread_cpu::CLOCK` for Pump and ActorsPump; no wall reading is kept beside them, as no use of one is named'
  - core/src/workers.rs records worker-job, mesh-job and column-job from the worker thread's CPU; worker-latency and edit-shown stay wall; `MorkTiming::clock` and every variant's doc comment name the clock each is read on
  - What a scope does when `thread_cpu::used` answers None is stated where it is timed (the pump, the actors' pump and a worker's job are then not counted, as the server's tick is not), and one helper reads a span of the thread's CPU for the tick, the pumps and the workers
  - 'A test holds the timings to D-NBONQOCRU2UWE2FN: the frame interval and the latencies alone are wall, every other non-GPU timing thread CPU'
  - server/tests/world.rs's PUMP_P99_LIMIT says it holds the pump's thread CPU, and the lines the tests print for the timings that moved name their clock
  - CI (ci.yml) green on task/pump-cpu
---

# task/pump-cpu

## Purpose
Time the core's own work scopes (the client's pump, the actors' pump and the workers' jobs) on the thread's CPU, as D-NBONQOCRU2UWE2FN says main-thread scopes are and the server's tick already is, so a figure judged against D-CBCY4M2MH23FPM7A reads the code, not the scheduler.

## Scope
In: capi/src/timings.rs (doc comments, `MorkTiming::clock`, a test), capi/src/state.rs#pump and #pump_actors, core/src/workers.rs's job timing, core/src/thread_cpu.rs (a span helper), server/src/sim.rs's tick reading through that helper, server/tests' PUMP_P99_LIMIT and the printed timing lines.
Out: budgets' values (re-judged by B-34HS on the reference machine); core/src/actors/layers.rs (task/twist-order's); the C client's own timings (already thread CPU); records outside this unit (harvested).

## Context & constraints
- D-NBONQOCRU2UWE2FN: main-thread scopes count thread CPU; frame interval and latencies alone are wall; each line names its clock. Windows' GetThreadTimes is tick-coarse and labelled so (`thread_cpu::CLOCK`).
- D-GFA2WEPZTFD5MWA7: the clock label is the core's, `MorkTiming::clock`, asked for by the C client through `mork_core_timing_info`.
- D-CBCY4M2MH23FPM7A: the 3 ms per-system budget is main-thread CPU; the tick is read as sim-thread CPU with wall beside as host health.
- D-PSG42SGCEEZ762OS: nothing allocates on these paths; the clock read is a system call into a stack timespec.

### Origin
Promoted from backlog: B-3NCM2M2I7ER7NRNT The core times its main-thread scopes (pump, actors' pump) on the thread's CPU, as the tick is

### Why
The client's pump and actors' pump are timed on wall time, while D-NBONQOCRU2UWE2FN has main-thread scopes count the thread's CPU, so a pump figure on a loaded or throttled host reads the scheduler, not the code. Whoever judges a pump against D-CBCY4M2MH23FPM7A's 3 ms reads them.

### Notes
- Performance work (overarching review 5, finding 1). D-NBONQOCRU2UWE2FN says main-thread scopes count the thread's CPU time, but capi/src/timings.rs's Pump and ActorsPump are wall (capi/src/state.rs#pump, #pump_actors time them with Instant::now()), and server/tests/world.rs's PUMP_P99_LIMIT holds that wall time. core/src/thread_cpu.rs#used now exists; record both from it, wall beside only where a use is named; PUMP_P99_LIMIT follows. EditShown is a latency and stays wall.
- Widened 2026-12-09 (platform-facts-once's call 2, Fable-checked; follows from D-NBONQOCRU2UWE2FN's why and D-CBCY4M2MH23FPM7A): the worker job durations worker-job, mesh-job and column-job are timed on the worker thread's CPU too; worker-latency stays wall. Their doc comments in capi/src/timings.rs name the clock; state what the worker path does when thread_cpu::used answers None. Windows' GetThreadTimes is tick-coarse, as D-NBON accepts.
- The clock's label is `MorkTiming::clock` (capi/src/timings.rs): a clock move changes that match and the variant's doc comment (D-GFA2WEPZTFD5MWA7).


## Next
The lead merges; finalize harvests the lines below.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Pump and actors' pump on thread CPU: capi/src/state.rs#pump and #pump_actors read `thread_cpu::used` / `thread_cpu::since` (7ef36f49); `MorkTiming::clock` gives `thread_cpu::CLOCK` for both; no wall reading kept (no use named).
- Worker jobs: core/src/workers.rs#work reads the worker thread's CPU for worker-job, mesh-job and column-job; latency stays `clock::now_ns` (wall); each variant's doc and `MorkTiming::clock` name the clock (7ef36f49).
- None: `thread_cpu::since` is the one span reader for the tick (server/src/sim.rs), the pumps and the workers; its doc, `MorkTiming`'s doc, state.rs's and workers.rs's say an untold span is left uncounted (a job's latency is still counted). `thread_cpu::tests::a_span_needs_its_start` tests only the None start; the None path itself is by reading. An uncounted span is now visible: world.rs's walk asserts the pump timing's count equals `MorkView::pumps`, the world scenario asserts worker-job's count equals worker-latency's, and c_api.rs's actors test asserts actors-pump's count equals `MorkActorsView::pumps` (the actors' pump is timed when done, as the table counts it).
- Test `timings::tests::only_the_frame_interval_and_the_latencies_are_wall` holds the wall set to {frame-interval, worker-latency, edit-shown}; passed locally (`cargo test -p mork-capi --lib timings`) and in CI.
- PUMP_P99_LIMIT's doc says it holds the pump's CPU, judged on Linux, Windows counting the clock per scheduler tick; world.rs's walk, drawn, roof and workers lines and interest.rs's line print `[clock]` for pump, mesh-job, column-job, worker-job and worker-latency. By reading: the format strings compile in CI; nextest hides a passing test's output (.config/nextest.toml), and the scenarios need compiled content this host's build folder lacks.
- CI run 48243124315 on 7ef36f49: green (linux incl. check, test, scenarios; windows). After the review's fixes, CI run 48245059551 on af6baf06: green (linux 7m7s, windows 2m43s), the three count assertions included.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-NBONQOCRU2UWE2FN's Consequences, replacing "B-3NCM2M2I7ER7NRNT changes which scopes use the clock." with "The core's own work is timed the same way: the pump and the actors' pump on the API thread's CPU, and the workers' jobs (worker-job, mesh-job, column-job) on the worker thread's, each span read by `thread_cpu::since`, as the tick is; a span whose CPU the system will not tell is left uncounted, never counted on another clock (task/pump-cpu)." and add the refs `core/src/thread_cpu.rs#since`, `capi/src/state.rs#pump` and `core/src/workers.rs#work`.
- [x] perf: performance work done: the pump, actors' pump, worker-job, mesh-job and column-job now read their thread's CPU, so a figure on a loaded or throttled host reads the code. Not done: no budget was re-set; PUMP_P99_LIMIT keeps its 3 ms (release) and one frame (debug), now on the pump's CPU, which can only read at or below the wall figure it held before. Gap: every earlier pump, actors-pump and job figure (evidence, learnings, the founding remesh spikes) was wall and is not comparable with the new ones; B-34HS's re-judge on the reference machine reads them anew. Windows' readings are tick-coarse (about 15.6 ms), so a sub-millisecond pump there reads 0 or a tick, as D-NBONQOCRU2UWE2FN accepts, so there only a pump's mean means anything, not its percentiles. What the pump figure lost: the API thread's waits for the pool's locks, which nothing holds apart yet (B-JYU2O6CFKXEM5CLF); the frame interval alone shows them. The actors' pump keeps its call count in the actors' view (`MorkActorsView::pumps`), now held to its timing's count.
- [x] decision: D-CBCY4M2MH23FPM7A: after the first sentence of its Consequences add "The pump's and the actors' pump's CPU likewise leave out the API thread's waits for the pool's locks (`core/src/workers.rs#Pool`), which nothing holds apart yet (B-JYU2O6CFKXEM5CLF measures them); the frame interval alone shows them." Add ref capi/src/state.rs#pump.
- [x] backlog: B-JYU2O6CFKXEM5CLF note: "Since task/pump-cpu, `timing pump` is thread CPU and no longer contains this lock wait."
- [x] backlog: B-MR7P4MBYNIWF7MO2: its line 12 becomes "Both figures were wall time; since task/pump-cpu `timing pump` is the API thread's CPU: re-measure before looking for a cause in the code."
- [x] backlog: B-3FGUTOQCAHMLI2S6: its line 12 becomes "The client's 2.4 ms was wall time; since task/pump-cpu `timing actors-pump` is the API thread's CPU: re-measure it against the bench first."
- [x] backlog: B-3NBAIFL3WAMWLEHR note: "The 2.94 to 3.52 ms figures are wall time, taken before task/pump-cpu; re-read on thread CPU."
- [x] backlog: B-34HS2RYG4D2XUCKU note: "The pump, actors' pump and worker-job figures are thread CPU from task/pump-cpu on; earlier ones were wall and do not compare."
- [x] backlog: (new, perf) the server's generation work (`world_work`, server/src/generation.rs) is timed on the generation thread's CPU through `thread_cpu::since`, wall beside if the load deadline needs it; WORLD_WORK_P99_LIMIT follows.

## Log
- 2026-12-09 initialized
- 2026-12-09 criteria written; execute
- 2026-12-09 pump, actors' pump and worker jobs on thread CPU through `thread_cpu::since`; the tick reads its span the same way
- 2026-12-09 CI 48243124315 green; evidence written
- 2026-12-09 Fable review (approve with changes): uncounted spans made visible by count assertions, actors' pump timed when done, PUMP_P99_LIMIT names its platform, nit fixes, harvest lines added; merged origin/main
- 2026-12-09 harvested: D-NBON and D-CBCY amended; B-JYU2, B-MR7P, B-3FGU, B-3NBA and B-34HS noted; backlog B-V6UF4E36PVWV4WAG; perf line in the closing commit
- 2026-12-09 phase execute → finalize
