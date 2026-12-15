---
phase: execute
parent: U-45X757YODQ7ARBVM
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - mork_core_actor_set_motion, _start_attack, _start_flinch and _set_head_yaw are gone from the public header and client/approved-headers.txt; the C tests and capi/tests/c_api.rs pass without them
  - The crowd bench (client/src/crowd.c) gets its mobs by the remote path and still runs (locally in software render)
  - The crowd bench's frame time through the deploy on the reference machine does not regress against a run of main before the change
  - mise run check, mise run analysis and timeout 10m mise run test pass on the branch tip, times recorded
---

# task/zombie-mob-calls

## Purpose
Retire the direct mob calls from the C API (zombie task 4): mork_core_actor_set_motion, _start_attack, _start_flinch and _set_head_yaw leave the public header; the crowd bench gets its mobs by the remote path

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
