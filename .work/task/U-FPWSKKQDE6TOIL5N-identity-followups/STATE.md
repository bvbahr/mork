---
phase: execute
parent: U-MMOSMXR34JPKLIJE
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - A join waiting on its gate when join_patience_ms runs out ends within the patience (seat_asked loops; withdraw's comment corrected), shown by a test
  - A key folder with loose permissions tells the player so on screen, not as a generic no-identity error
  - Key creation works, or says plainly why not, on a filesystem without Unix modes or hard links; the key is made under the pins lock
  - The client starts with a non-ASCII Windows user name (APPDATA read as UTF-8, wide API), with a test where one is possible
  - The known-servers screen can forget a server deliberately; the next join to it asks afresh; shots of the screen
  - CI (dispatched) is green apart from what task/green-ci fixes
---

# task/identity-followups

## Purpose
Close the identity re-check's four should-fixes and add the owner's 'forget this server' to the known-servers screen.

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
