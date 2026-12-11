---
phase: finalize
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
Finalize. The p50 gap to the bench is the machine's clock, not mork's code: the levers are ranked below and nothing in the composer changes here. Criterion 2 is partly met: the spikes above the floor-clock median, and the limits trial's 3.4 and 4.9 ms at 192 (not recurring), stay unexplained and go to the backlog.

## Evidence
All on the reference machine, thread CPU, powersave (the owner's setting). Logs under /scratch/agent1/mork/U-PAZSVJZ3RHP6ZTM2/logs (`<run>/run/`: crowd-client.log, crowd.stamp, world.log, pump-diag.csv); the diagnostic tables from diag.py and floor.py beside it.
- The client, `crowd n` alone at the task's base (e63ff43a), others under 1 % of the machine (base-192-1..3, base-256-1..3): actors-pump at 192 p50 1712–1743, p99 1824–1871, max 1961–2667 us; at 256 p50 2272–2303, p99 2368–2527, max 2603–2868 us. None over 3 ms. Its main thread is busy about 3.3 ms of a 7.7 ms frame at 192 (frame p50 3264..3295 us, frame interval p50 7616..7679 us, base-192-1).
- A light-diagnostic actors trial with the trial driver polling (light-trial-1, run/trials/actors/rungs): 128 p50 1168..1183 us; 256 held in all three runs, max 2.5–2.8 ms; 384 broke, its floor-clock pumps 3.5 ms.
- The bench (dd21712a, bench3-1; the pump-first order of 7ceaddee in bench2-1 read the same within 1 %), same crowd: back to back p50 246 / 370 / 493 us at 128 / 192 / 256; each frame after 5 ms idle p50 1168 / 1727 / 2284, p99 1223 / 1790 / 2353, max 1975 / 2447 / 2584 us. The idle pace matches the client's p50 within 1 % at 192 and 256 (base runs) and at 128 (the trial's rung).
- Cause of the p50 gap, from a diagnostic variant logging each pump's thread CPU with the core's clock after it (`scaling_cur_freq`), voluntary and forced switches, migrations and faults (light-192-1, light-192-2, light-256-1, light-256-2): the pump's cost follows the clock, correlation -0.93, -0.92, -0.97 and -0.97 (diag.py, the first 1500 pumps skipped). 85 % and 83 % of the 192-actor pumps ran at 800 MHz, the floor, at a p50 of 1.77 and 1.76 ms; at 1.2 GHz 1.18 and 1.20 ms; above 2.5 GHz 0.51–0.56 ms (floor.py). The main thread idles more than half of each frame waiting for the GPU, so the core is clocked down when the pump begins. The pump's cycles are the bench's (1.77 ms at 0.8 GHz against 0.37 ms at about 3.6 GHz): the 4.7-fold gap is the clock, not cache, the driver's thread or the timing scope. A heavier variant whose counters read /proc and sysfs before each pump raised the clock and the client's p50 fell to 720–728 us at 192 (diag-192-1, diag-192-2): the same cause from the other side.
- Worst frames, partly explained: the slowest pumps of every diagnostic run sit at the floor clock, so the floor is part of every worst frame. What lifts them up to 1.55 times that clock's median is not shown: none was preempted or moved (wall minus thread CPU under 0.5 ms, no migrations, forced switches in under 1 % of pumps, no faults), and the bench, with no GPU, driver or client on the machine, reaches 2.0 to 3.6 ms after idle too (bench2-1, bench3-1), so it is not the client's. Candidates, unproven: the interrupt time this kernel charges to the interrupted thread, and a busy hyperthread sibling (diagbench-1, back to back with a spinner on the sibling against none: p50 414 against 252 us at 128, 653 against 384 at 192, 862 against 526 at 256; on another core 265 / 396 / 527). The limits trial's 3.4 and 4.9 ms at 192 did not recur on 2026-12-11 in 13 client runs at 192 and 256 (base-192-1..3, base-256-1..3, light-192-1..2, light-256-1..2, light-trial-1 256-1..3), whose worst was 2.87 ms.
- No fix in mork's code: the composer does the same work in the client as in the bench. The levers, ranked by what they buy on the reference machine against what they cost:
  1. Fewer cycles per actor (about 7,000 at 192 in a pump): every cut shows in full at the floor clock, where 3 ms holds about 330 actors by p50, and by worst frame 256; the composer's code, a unit of its own.
  2. Reduced-rate posing for distant actors (design call): cost falls with the share posed less often; the crowd's far half posed every other frame would cut about a quarter.
  3. Composing across workers (design call): the main thread's share falls with the workers, but the workers run at the same idle-lowered clocks, and the frame's total CPU does not fall.
  4. The governor: performance, or a floor raised, would cut the pump 2 to 4.5 fold; it is the owner's setting (L-B4FDU6J4UGHQGRBS) and changes what every budget on the reference machine means.
  5. The trial driver's polling: not shown to matter; the polled trial of 2026-12-11 held 256.
- Checks on dd21712a with this state: `dp check` ok; `env -u MORK_OUT mise run check` passed, 29 s of 60 (check-5.log); `mise run test` passed, 104 s of 151 (test-2.log, on the build host, not judged); logs in /scratch/agent1/mork/U-PAZSVJZ3RHP6ZTM2.

## Harvest
- [x] perf (in the closing commit): actors-pump on the reference machine at 192 / 256 actors p50 1.73 / 2.29 ms, max 2.0–2.9 ms, at the 800 MHz floor clock; the bench back to back 0.37 / 0.49 ms, after 5 ms idle 1.73 / 2.28 ms; 384 actors break 3 ms. No change to the client's figures. Not done: the spikes above the floor median are unexplained, the limits trial's 3.4 / 4.9 ms at 192 were not reproduced, and the composer's cycles go to the backlog.
- [x] learning (L-G7PS3MIVRPPJ5CTQ): on powersave, a main-thread system's CPU in the client is read at the governor's floor clock (800 MHz and 4.7 times the bench's back-to-back time, when measured): the pump costs the bench's cycles there; set a bench beside a frame run at a pace with idle between iterations.
- [x] learning (L-EIHWGC6R7GBEUADI): anything run on the main thread just before a system raises the clock that system runs at; a diagnostic that reads /proc or sysfs before a timed scope halves it, so counters around a timed scope are read after it.
- [x] backlog (B-YQYKVBXID4UQALRM): cut the composer's cycles per actor (about 7,000 in the pump): at the floor clock every cut raises the actors' limit in proportion.
- [x] backlog (B-Y2USTBOURUFGQ3NX): actors-pump's spikes above the floor-clock median on the reference machine (up to 1.55 times, and the limits trial's 3.4 / 4.9 ms at 192, not reproduced on 2026-12-11): candidates the interrupt time this kernel charges to the interrupted thread, and a busy hyperthread sibling.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 actors_pump::bench added to the world tests: the trial's crowd composed by `Table::pump` alone, on the thread's CPU
- 2026-12-11 the bench times its pumps at a second pace, each after 5 ms of idle, as the client's main thread idles: the clock a pump runs at is the client's gap to the bench
- 2026-12-11 measured: the client's pump runs at the reference machine's floor clock, which explains its p50 gap to the bench; the idle-paced bench matches it; the spikes above the floor median stay unexplained; the levers ranked, no change to the composer
- 2026-12-11 review: the bench idles before each frame's script, as the client does; re-measured
- 2026-12-11 merged to main (branch CI 48841329877; check and the suite at the merge, 91 s of 151)
- 2026-12-11 phase execute → finalize
