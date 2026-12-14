---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - The determinism test's slow case fails deterministically when the slow side is not behind (no reliance on a sleeping thread being late), shown fail-first
  - A sim-level test pushes a late input and checks the tick it applies at, failing first against a planted off-by-one; the late-input scenario's weak bound is dropped or tightened
  - check, the suite and dev-proc check pass; servers.txt unchanged or shrunk
---

# task/walk-test-guards

## Purpose
The walk's determinism test and its late-input guard fail when what their names promise breaks, not only by luck of a thread's timing.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-SBHINB5CTBPSP2HO Tighten the two walk tests that guard less than their names

### Why
Two walk tests guard less than their names say.

### Notes
- The slow case of the determinism test relies on a sleeping thread being behind; it can only fail if that thread is never late.
- The late-input scenario's upper bound can hardly fail; the pilot unit test is the real guard. A sim-level test that pushes a late input and checks the tick it applied at would close it.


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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
