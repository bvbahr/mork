---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The view trial's 160 m rung (`frame-unsynced trial-view-160`) ran on the reference machine through deploy from main and from main without the counters (the probe patch, /scratch/agent1/mork/U-XGKCYOYXWOQJPJSP-probe.patch), alternated, with each run's validity, which runs count, and per build the pump's window figures and the join, with their spread, in Evidence
  - 'Evidence states what the counters cost `submit` against that spread: a figure, or that it is inside the noise, with the bound that shows it'
  - 'A call is made and its reason recorded: the counters kept or removed; or, where it is the owner''s, a checked dert sheet and the unit held on the owner'
---

# task/queue-counters

## Purpose
Learn whether the workers' queue counters (`refused`, `most_out`) cost `submit` anything measurable, so they are kept or removed on a figure rather than a guess.

## Scope
In: an A/B of main against main without the counters' writes in `submit`, on the reference machine's view trial at 160 m; the call on the counters.
Out: the queue's capacity (L-O4XVKRUNRQACBUCB settled it); the join's own cost at 160 m; any other change to `submit`.

## Context & constraints
- The counters are as the item says (core/src/workers.rs `Pool::submit`): a refusal loads and stores `refused`; an accepted task loads `most_out` and branches, storing only when the high-water rises. Only the API thread writes them, so no read-modify-write. They are reported once at the end (client/src/report.c `report_queue`) and read by the trial driver (tools/harness/src/trial/logs.rs `queue`).
- At 160 m on the reference machine the queue is full in every run, with 1,228 to 2,225 refusals a run (L-VCVFIH5LDN32DY64, L-O4XVKRUNRQACBUCB).
- One rung runs alone through deploy (L-FZJWGOXKLMO5GD3P); a deploy runs alone in its checkout (L-7AXGZLQWRJYLKZRV); repeated runs overwrite each other's logs, so each is copied out (L-F6CYOPBOJF6EGS23); the without side is a variant of the current code in a worktree of its own (L-FXJDTYU3CTE6LPPL).
- A sub-millisecond frame-thread cost is read from the mean, not a p99 gap (L-TREXIWCPV5R5QWPQ).

### Origin
Promoted from backlog: B-CNQQGNPQCVBJPYZ4 perf: measure what the workers' queue counters cost submit

### Why
perf (task/trial-driver). The workers' queue counters (core/src/workers.rs `refused`, `most_out`) cost each `submit` one more relaxed load and a branch, a store only when the high-water rises, and a load and a store on each refusal; no read-modify-write, as the API thread alone writes them. Their cost is unmeasured.

### Notes
Measure `submit`'s cost with and without them on the reference machine's view trial (the pump's timing at 160 m, where the queue is full and refusals run to thousands a run), or show it inside the pump's noise.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Measured, and the call is made: the counters are kept. Ready for finalize once the lead has turned Harvest into records on main (AGENTS.md, Where unit records are edited).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Builds: A is main with this unit's records (de308a6e, `changes clean`). B is the same commit with the probe patch applied uncommitted in a detached worktree of its own (`changes 213c3660…`). The patch is /scratch/agent1/mork/U-XGKCYOYXWOQJPJSP-probe.patch (sha256 85fd499f…). It takes out the `refused` store on a refusal and the `most_out` load, compare and store on an accepted task, and nothing else, so B reports 0 and 0.
- Runs: `mise run deploy U-XGKCYOYXWOQJPJSP frame-unsynced trial-view-<m>`, bare, one at a time, on the reference machine (i7-6820HQ, powersave, balanced profile on AC). Each run's logs were copied out before the next run (L-F6CYOPBOJF6EGS23). The order was ABBA, three rounds at 160 m (runs 1 to 12). At 192 m it was ABBA, two rounds (runs 13 to 20), because 160 m no longer refuses anything (below). Every run exited 0. None was void: others used 0.5 to 0.7 % of the machine before a run and 0.9 to 1.7 % during it, against a 7 % limit. Every window was whole at open and at close, and none was short. **All 20 runs count.**
- Logs: http://10.11.1.21:8765/_/s/acfcw6ywai (the text logs of each run). One line per run: http://10.11.1.21:8765/_/s/dtj3bim7f3. Full copies, shots included, are under /scratch/agent1/mork/U-XGKCYOYXWOQJPJSP/run-*/.

| rung | build | runs | join (connect-to-playable) ms, min..max | mean | sd | window pump mean us (per run) | pump p99 us | queue |
|---|---|---|---|---|---|---|---|---|
| 160 m | A, counters | 6 | 4,868.7..5,207.0 | 5,040.4 | 144 | 15..16 (15.7) | 35..44 | 0 refused, at most 14,603..14,894 out |
| 160 m | B, without | 6 | 4,778.7..5,276.7 | 5,021.2 | 169 | 15..18 (16.5) | 34..46 | (not counted) |
| 192 m | A, counters | 4 | 5,881.0..6,067.5 | 5,944.4 | 84 | 16..17 (16.5) | 40..51 | 7,712..8,495 refused, 16,384 out (full) |
| 192 m | B, without | 4 | 5,713.2..6,188.5 | 5,955.5 | 194 | 17..19 (17.8) | 42..48 | (not counted) |

- **The window's pump does not run `submit`.** The measured window opens only once the view is whole (client/src/measure.c `measure_frame_end`) and clears the timings at open. No run had a single worker job in its window. So the pump's window figures cannot show the counters at all. Their A/B gaps (about 1 us on the mean, a few us on p99, with the sign changing between rungs) are build-to-build noise, as L-TREXIWCPV5R5QWPQ warns. `submit` runs while the view fills, before the window opens, and the join is the figure that spans that time.
- **The join, with and without the counters:** at 160 m, A minus B is +19 ms, with a standard error of about 91 ms. At 192 m, where refusals run to thousands, it is -11 ms, standard error about 106 ms. Both gaps sit well inside each build's own spread (sd 84 to 194 ms), and their signs disagree. No cost was measured.
- **Bound (an estimate, not measured):** a 192 m join submits at least 65,000 accepted tasks (31,213 chunks built, as many meshed, 2,601 columns) and about 8,200 refusals. The high-water can rise at most 16,384 times. At a generous 2 ns for each accepted task's load and predicted branch, and 5 ns for each store, the counters cost about 0.26 ms per join. Even at four times that, the total is under 1.1 ms, about a hundredth of one sd of the join. Each accepted `submit` also takes the queue's mutex and calls `notify_one`, which already costs much more than the counters' load and branch.
- **Call: kept.** What they cost `submit` is inside the noise, both measured (the join's A/B gap at both rungs) and bounded (under about 1 ms per join). They are also the only view of queue pressure that the trial driver reads (tools/harness/src/trial/logs.rs `Queue`), and the queue trials rest on them (L-VCVFIH5LDN32DY64, L-O4XVKRUNRQACBUCB). No code changed.
- **Found along the way:** on current main the 160 m rung no longer fills the queue on the reference machine. It refused 0 tasks, with at most 14,603 to 14,894 out. Its join is now 4.78 to 5.28 s (mean 5.03, 6 of 12 runs under 5 s), where L-VCVFIH5LDN32DY64 recorded the queue full and 1,441 to 1,784 refusals a run, and L-O4XVKRUNRQACBUCB a mean of 5.64 s. 192 m now fills the queue, with 7,712 to 8,495 refusals.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-ZSEFQBKWHLFDFIZB): the workers' queue counters (`refused`, `most_out`) stay in `submit`. Their cost to it is inside the noise: the view trial's join, with and without them on the reference machine, differs by +19 ms at 160 m and -11 ms at 192 m against sds of 84 to 194 ms, and a generous bound is under about 1 ms per join. They are the trial driver's only view of queue pressure (refs: core/src/workers.rs#submit, tools/harness/src/trial/logs.rs#Queue)
- [x] learning (L-YG7PPZD42HTXSBIM): a limits trial's measured window opens once the view is whole, so it holds no worker jobs, and its pump figures cannot show what `submit` or the workers' queue cost. That cost lands before the window opens: in the join, and in the fill up to `measure-open` (refs: client/src/measure.c#measure_frame_end)
- [x] learning (both updated): update L-VCVFIH5LDN32DY64 and L-O4XVKRUNRQACBUCB. On main at de308a6e the reference machine's 160 m rung refuses nothing (at most 14,603 to 14,894 out) and joins in 4.78 to 5.28 s (mean 5.03, n=12). 192 m is now the first rung to fill the queue, with 7,712 to 8,495 refusals and a join of 5.71 to 6.19 s (n=8)
- [x] backlog (B-PHRGSAWCU2PNIIMB) (perf): the view trial's 160 m join on the reference machine is now 4.78 to 5.28 s (mean 5.03 s, n=12) against the 5 s budget (D-CBCY4M2MH23FPM7A), down from 5.64 s on 2026-12-09. slice/limits should take the whole view trial again, to see whether the view's limit has moved from 128 m
- [x] process (closing commit): B-CNQQGNPQCVBJPYZ4 named the pump's window at 160 m as where the counters' cost would show, but that window runs no `submit` and 160 m no longer refuses. A perf item should name the figure whose span covers the code it asks about, and its numbers should be checked against current main before the item is run
- [x] perf: measured only, and no code changed. Done: the counters' cost to `submit` on the reference machine, at 160 and 192 m, ABBA, 20 runs, all counted; inside the noise. Not done: a direct timing of `submit` (it has no bench, and the join's noise is about a thousand times the bound). Gaps left: none for this unit; the view's moved join is the backlog item above

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 measured: 12 ABBA runs at 160 m and 8 at 192 m on the reference machine, all counted; the counters' cost is inside the noise; kept
- 2026-12-11 phase execute → finalize
