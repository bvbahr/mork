---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The actor table's pump walks only live slots per kind, so its cost follows the crowd, not the capacity
  - A test shows the pump's result unchanged (same poses and palette) on a sparse and a full table
  - A build-host bench shows the pump's cost on a sparse large-capacity table falling; the reference machine's judged reading is left to a follow-up or done if the machine is free
  - Check and the suite pass; a perf Harvest line
---

# task/pump-live

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-3NBAIFL3WAMWLEHR Pump only live actors, not every kind times the whole capacity

### Why
The actors' pump is a main-thread system held to 3 ms (D-CBCY4M2MH23FPM7A); at 300 actors it reads 2.94 to 3.52 ms p99 on rob1, and walking every kind across the whole capacity costs with the table's size, not the crowd's.

### Notes
perf. The actor table's pump walks every kind across its whole capacity (core/src/actors/table.rs#pump), so a sparse table costs as much as a full one. Walk the live slots per kind.
- Terrain's crowd run on rob1 (300 actors): actors pump p99 3.52 ms, over the 3 ms system share.
- The walk is a slot check per kind, small beside composing, so it is unlikely to explain B-3FGUTOQCAHMLI2S6's threefold cost; measure both before folding them together.
- The 2.94 to 3.52 ms figures are wall time, taken before task/pump-cpu; re-read on thread CPU.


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
- 2026-12-11 phase initialize → execute
