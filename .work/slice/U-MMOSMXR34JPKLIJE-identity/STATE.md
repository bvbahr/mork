---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - A client keypair identifies the player and the server has a stable key; a client trusts a server on first use and pins it
  - Scenario tests cover a reconnect that restores the character's position, a changed server key and a refused trust
  - The refused trust is driven through the base UI screen, which gains its trust states (first use, changed key, refused), with shots
  - The crypto provider is revisited and the outcome recorded (D-2ALCNHCOIESHETD5)
  - The handshake's added cost to join and the server's per-player memory are measured on rob1 against the budgets
---

# slice/identity

## Purpose
Slice 11a of shared-world's PLAN.md: the same player comes back. A stable server key, a client keypair that identifies the player, servers trusted on first use (D-PGXHPDFUMPM7NPDX), and a character whose position and kit survive a reconnect.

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
