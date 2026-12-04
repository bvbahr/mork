---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - Movement is a tick-stepped core function of an actor's state, its input and the chunks around it, with voxel collision; the same function serves every actor (D-PEN2IMC2LDAPWBO2) and is deterministic within a build
  - Clients send movement input stamped with the tick it was made for; the sim applies it at a tick boundary by seat and sequence, a late input at the next boundary and acknowledged with the tick it took, one past the content's lead window refused (D-NQZOY45L24TQMRQ7)
  - The sim holds the chunks around each player resident for collision (B-TNUSO73AGY5D2FU2) and the actor table, both sized from server content into the frozen block; a join spawns the player's actor and a leave removes it
  - The server replicates actor states to each client within its interest, inside the bandwidth budget (D-CBCY4M2MH23FPM7A); the client draws other players as composed humanoids at the replicated states
  - Scenario tests walk scripted players against voxel collision (walls, steps, falls) and show two clients seeing each other move; the counting-allocator test holds steady play with walking to no allocation on the sim
  - mise run test passes in budget; quiet stamped rob1 world and bench runs report tick p99 with 8 walking players against 8 ms and the steady send rate per player against 256 kbit/s
---

# slice/walk

## Purpose
Players are actors that walk the shared world, simulated by the server, so 6c can add digging and 8 only adds prediction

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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
