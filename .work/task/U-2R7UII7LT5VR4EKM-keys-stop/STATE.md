---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - A windowed client run with neither --shot nor --ticks stays in the world until the player quits; WASD, the turn keys and jump keep working
  - A drawn suite step (window play) holds it, failing on the pristine client
  - The server's stop report prints steps held and load overruns
  - CI (linux, windows) is green; the owner confirms in play
---

# task/keys-stop

## Purpose
The owner's keys stopped about 9 s into mise run run: the window client ran its visit as a timed probe and left the session while being played (owner's report, drive-calls/2026-12-08-keys-stop).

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
