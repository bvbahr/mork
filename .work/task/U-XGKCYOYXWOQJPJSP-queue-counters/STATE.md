---
phase: initialize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'TODO: observable outcome that proves this unit is done'
---

# task/queue-counters

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-CNQQGNPQCVBJPYZ4 perf: measure what the workers' queue counters cost submit

### Why
perf (task/trial-driver). The workers' queue counters (core/src/workers.rs `refused`, `most_out`) cost each `submit` one more relaxed load and a branch, a store only when the high-water rises, and a load and a store on each refusal; no read-modify-write, as the API thread alone writes them. Their cost is unmeasured.

### Notes
Measure `submit`'s cost with and without them on the reference machine's view trial (the pump's timing at 160 m, where the queue is full and refusals run to thousands a run), or show it inside the pump's noise.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
