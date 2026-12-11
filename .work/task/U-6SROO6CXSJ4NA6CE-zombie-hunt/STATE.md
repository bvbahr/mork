---
phase: execute
parent: U-45X757YODQ7ARBVM
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - 'every PLAN 1.4-1.7 test passes: residency and sim light inputs, the mobs and hunt module tests, the desk spawn/remove/perception reads, the night phases, the crowd''s hunt phase, allocation.rs and the capi remotes test'
  - mise run check and mise run test pass on the branch; CI linux and windows green
  - scenario-world carries stand8 and hunt, and the desk phase's spawn stress shapes, ready for the lead's measured run
---

# task/zombie-hunt

## Purpose
Steps 4-7 of slice/zombie's task 1 (PLAN.md): the server's light inputs, the mobs table with the hunt and spawning, the night phases and the shared world's hunt phase with the client, on the core merged at 5dd55a9c. The measured run and step 8 (play) are the lead's.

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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
