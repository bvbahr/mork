---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - '`a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did` and `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did` in `server/src/residency.rs` build their slow loads through `Loads::next_waited`, with no sleep, and assert the exact number of overruns, shown fail-first'
  - check, the suite and dev-proc check pass; servers.txt unchanged
---

# task/residency-wait-tests

## Purpose
The residency tests named for a late load show a late load on every machine.

## Scope
In: the two tests in `server/src/residency.rs` and the test-only waiter hook on `Loads`.
Out: production code paths.

## Context & constraints
The hook (`Loads::next_waited`, `stop_waiting`, `#[cfg(test)]`) landed with walk-test-guards (12d69a35); the walk determinism test in `server/src/sim.rs` is the model.

### Origin
Promoted from backlog: B-72NRDOCU5NUHQBFW Residency's slow-load tests wait on the load instead of sleeping

### Why
Two residency tests make a load slow with a sleep, so a fast machine can finish the load in time and the test then no longer shows the late case it is named for. The walk determinism test already drives its slow case through the waiter hook on `Loads`, so the same hook can make these two exact.

### Done-when
- `a_chunk_is_held_exactly_load_ticks_after_it_is_sent_whatever_the_thread_did` and `tops_are_absent_until_load_ticks_after_send_whatever_the_thread_did` in `server/src/residency.rs` build their slow loads through `Loads::next_waited`, with no sleep, and assert the exact number of overruns.

### Notes
From task walk-test-guards (U-JQ4RKODGH26VHEKL).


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
