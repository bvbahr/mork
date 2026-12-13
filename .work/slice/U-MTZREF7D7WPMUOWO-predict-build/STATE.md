---
phase: initialize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-13
success_criteria:
  - Scenario tests cover acknowledge, deny and roll back of a predicted break and place
  - Two players building under impairment stay in sync
  - The owner judges building feel in play
---

# slice/predict-build

## Purpose
Break and place as predicted actions that the server acknowledges or denies (reach, occupancy, unloaded chunk, out of the eye's sight, D-6YBFH3WEBI7SLHEA), with rollback: milestone PLAN slice 9, after predict-walk's tracer.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Design (Opus designer), parallel with predict-walk task 2. Must settle first: the aim and dig origin (predict-walk task 1 used the shown pose as a deliberate deviation); how a predicted edit enters replay collision without being written into the replica; denial and rollback with one sequence per acknowledgement or refusal. Source: direction review after predict-walk task 1 (scratchpad direction-review-predict-walk-t1.md).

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
- 2026-12-13 initialized
