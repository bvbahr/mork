---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - A player breaks and places blocks through input the server simulates on its tick (not predicted); scenario tests show every client's chunk hashes agreeing after scripted players dig and build, also under loss
  - The window client breaks and places the block the player looks at, and the other client sees the edit and its relight
  - The server tick and the client frame hold their budgets (D-CBCY4M2MH23FPM7A) on rob1 while players edit, measured with the stamped instruments
  - The owner and a second player walk and dig together on the LAN (owner-judged in play)
---

# slice/dig

## Purpose
Slice 6c of shared-world's PLAN.md: break and place simulated by the server, seen by every client. With it main is the first playable.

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
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
