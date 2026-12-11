---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The world scenario's join_to_playable is split into its phases (connect, handshake, first chunks requested, meshed, playable) on the reference machine, each with its share across at least three judged runs
  - The split is on a sheet for the owner, with a recommendation checked against the code
  - mise run check and mise run test pass
---

# task/join-split

## Purpose
The world scenario's viewer joins in 5.43 to 5.56 s against the 5 s join budget; the owner keeps 5 s and asks where the time goes before deciding whether it is a cost to fix or a limit to move (sheet scenario-breaches, join: find-then-ask).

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
