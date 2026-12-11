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
Finalize: the cause is the machine's clock, not mork's code, so the levers are ranked for the owner below and nothing in the composer changes here.

## Evidence
All on the reference machine, thread CPU, powersave (the owner's setting).
- The client, `crowd n` alone at the task's base (e63ff43a), three runs each, others under 1 % of the machine: actors-pump at 192 p50 1712–1743, p99 1824–1871, max 1961–2667 us; at 256 p50 2272–2303, p99 2368–2527, max 2603–2868 us. None over 3 ms. A light-diagnostic actors trial (trial driver polling) held 256 in all three runs (max 2.5–2.8 ms) and broke at 384 (floor-clock pumps 3.5 ms).
- The bench (7ceaddee), same crowd: back to back p50 247 / 369 / 493 us at 128 / 192 / 256; each pump after 5 ms idle p50 1170 / 1727 / 2281, p99 1249 / 1787 / 2353, max 2399 / 2081 / 3554 us. The idle pace matches the client's p50 within 1 % at every count.
- Cause, from a diagnostic variant that logged each pump's thread CPU with the core's clock after it (`scaling_cur_freq`), voluntary and forced switches, migrations and faults: the pump's cost follows the clock (correlation -0.90 to -0.97 over each run). 80 to 85 % of the client's 192-actor pumps run at 800 MHz, the floor, at 1.77 ms; at 1.2 GHz 1.18 ms; above 2.5 GHz 0.5 ms. The main thread idles more than half of each frame waiting for the GPU, so the core is clocked down when the pump begins. The pump's cycles are the bench's (1.77 ms at 0.8 GHz against 0.37 ms at about 3.6 GHz): the 4.7-fold gap is the clock, not cache, the driver's thread or the timing scope. A heavier variant whose counters read /proc and sysfs before each pump raised the clock and halved the client's p50 (728 us at 192): the same cause from the other side.
- Worst frames: the slowest pumps of every diagnostic run sit at the floor clock, up to 1.55 times that clock's median. None was preempted or moved (wall minus thread CPU under 0.5 ms, no migrations, forced switches in under 1 % of pumps, no faults). The bench, with no GPU, driver or client on the machine, reaches 2.1 to 3.6 ms after idle too, so the spikes over the floor median are the machine's, not the client's. The interrupt time this kernel charges to the interrupted thread and a busy hyperthread sibling (the bench: 1.7 times the cost at the same pace) are the candidates for that rest; the limits trial's 3.4 and 4.9 ms at 192 did not recur in 12 client runs at 192 and 256 today.
- No fix in mork's code: the composer does the same work in the client as in the bench. The levers, ranked by what they buy on the reference machine against what they cost:
  1. Fewer cycles per actor (about 7,000 at 192 in a pump): every cut shows in full at the floor clock, where 3 ms holds about 330 actors today; the composer's code, a unit of its own.
  2. Reduced-rate posing for distant actors (design call): cost falls with the share posed less often; the crowd's far half posed every other frame would cut about a quarter.
  3. Composing across workers (design call): the main thread's share falls with the workers, but the workers run at the same idle-lowered clocks, and the frame's total CPU does not fall.
  4. The governor: performance, or a floor raised, would cut the pump 2 to 4.5 fold; it is the owner's setting (L-B4FDU6J4UGHQGRBS) and changes what every budget on the reference machine means.
  5. The trial driver's polling: not shown to matter; today's polled trial held 256.

## Harvest
- [ ] perf: actors-pump on the reference machine at 192 / 256 actors p50 1.73 / 2.29 ms, max 2.0–2.9 ms, at the 800 MHz floor clock; the bench back to back 0.37 / 0.49 ms, after 5 ms idle 1.73 / 2.28 ms; 384 actors break 3 ms. No change to the client's figures.
- [ ] learning: on powersave, a main-thread system's CPU in the client is read at the clock the core idles to: the pump costs the bench's cycles at 800 MHz, 4.7 times its back-to-back time; set a bench beside a frame run at a pace with idle between iterations.
- [ ] learning: anything run on the main thread just before a system raises the clock that system runs at; a diagnostic that reads /proc or sysfs before a timed scope halves it, so counters around a timed scope are read after it.
- [ ] decision: the owner: does the 3 ms per system mean at the clock an idle-paced frame leaves the core (today's reading, 800 MHz on the reference machine), or is the reference machine's governor or floor to change? The actors' limit, 256 today, follows from it.
- [ ] backlog: cut the composer's cycles per actor (about 7,000 in the pump): at the floor clock every cut raises the actors' limit in proportion.



## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 actors_pump::bench added to the world tests: the trial's crowd composed by `Table::pump` alone, on the thread's CPU
- 2026-12-11 the bench times its pumps at a second pace, each after 5 ms of idle, as the client's main thread idles: the clock a pump runs at is the client's gap to the bench
- 2026-12-11 measured: the client's pump runs at the reference machine's floor clock; the idle-paced bench matches it; the levers ranked, no change to the composer
