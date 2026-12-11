---
phase: execute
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
Build A (this branch) and B (the probe patch, in a detached worktree of its own), then deploy `frame-unsynced trial-view-160` in ABBA order, three rounds, copying each run's logs to /scratch/agent1/mork/U-XGKCYOYXWOQJPJSP/.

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
