---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - actors-pump's p50, p99 and worst frame on thread CPU at 192 and 256 actors on the reference machine set beside the bench's composing figure for the same crowd
  - The cause of the worst frames named with evidence (a profile or counters on the reference machine), not guessed
  - A fix made if the cause is in mork's code and the fix is clean, judged by interleaved runs on the reference machine; otherwise the levers ranked for the owner
  - Check and the suite pass; a perf Harvest line
---

# task/pump-worst

## Purpose
On the reference machine the actors' whole-frame limit is bound by actors-pump's worst frame against D-CBCY4M2MH23FPM7A's 3 ms per system (slice/limits: 192 actors broke it in 2 of 3 runs at 3.4 and 4.9 ms, 256 in every run), and the client composes much slower than a bench does. Find why, with evidence, and fix it if the cause is mork's and the fix clean.

## Scope
In: the crowd run's 192 and 256 rungs on the reference machine; a bench of the same crowd's pump there (`actors_pump::bench`, server/tests/world.rs); the worst frames' cause from counters the reference machine gives without perf (it has none, and no root); a fix in mork's code judged by interleaved runs; otherwise the levers ranked.
Out: composing across workers and reduced-rate posing for distant actors (design calls, ranked not built); the composer's own speed beyond what the cause asks.

## Context & constraints
- L-3BRX7IV4VTFUCQIC: the table's walk is not the cost.
- The reference machine has no perf and no root; its kernel charges interrupt time to the interrupted thread (no IRQ_TIME_ACCOUNTING), HZ 250, intel_pstate active on powersave with balance_performance.
- A diagnostic build is an uncommitted variant in a worktree of its own (L-FXJDTYU3CTE6LPPL), never committed here.

### Origin
Promoted from backlog: B-3FGUTOQCAHMLI2S6 Why composing costs three times more in the client than in the bench

### Why
On rob1, composing 300 actors takes 0.73 ms p50 in the bench but 2.4 ms in the client's pump, on the same CPU. Something in the client (cache pressure, the GPU driver's thread, the timing scope) triples the cost.

### Notes
perf. Profile the client's pump on the reference machine before optimising the composer itself; then consider composing across workers and reduced-rate posing for distant actors.
- The client's 2.4 ms was wall time; since task/pump-cpu `timing actors-pump` is the API thread's CPU: re-measure it against the bench first.
- task/pump-live (U-5XCJ4OY5DCMUYVKA) measured the pump's walk over every slot at about 2 us of a pump at 1024 slots on the build host and left it, as the client's table is sized to its crowd: actors-pump's 3.3 to 4.9 ms worst frames at 192 to 256 actors on the reference machine are not the walk. Re-read them on thread CPU when this item is taken up, against the bench's composing figure.


## Next
Crowd 192 and 256 at the task's base on the reference machine, three each, interleaved; then `actors_pump::bench` there; then a diagnostic variant (per-pump counters, and the bench with the client's idle between pumps).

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 actors_pump::bench added to the world tests: the trial's crowd composed by `Table::pump` alone, on the thread's CPU
- 2026-12-11 the bench times its pumps at a second pace, each after 5 ms of idle, as the client's main thread idles: the clock a pump runs at is the client's gap to the bench
