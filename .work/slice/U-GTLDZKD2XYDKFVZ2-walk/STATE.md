---
phase: finalize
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
- rob1 at 0a5266e (load 0.17, release, clean): world 10 of 10; 8 walkers tick p50 300 us, p99 428-431 us, 0 of 2400 walking player-ticks held, 0 loads waited, 0 refused, 76 kbit/s steady to the busiest; bench tick busy p99 296-299 us, 0 of 402 ticks missed. Later commits change no timing path.
- Determinism: a chunk is visible at exactly load_ticks; the same inputs give identical actor states tick by tick whatever the generation threads do, a hold included (sim.rs determinism test, mutation-checked).
- Scenarios: walking, a wall, a one-voxel ledge, late inputs at the next boundary, a hold refusing nothing from a full-lead client, actor incarnations, seats spread apart.
- Camera in the player's eyes from the first walking key-down; content's views fly until then; UI takes keys only while a button screen is up.
- Reviews: three Opus rounds; the last found only lows, fixed at 43fb0fa. Merged suite 69 s of 120 at load 44.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: load visibility at exactly load_ticks, unbounded wait → D-EPAZAW7B2F6GAWUE
- [x] decision: a player steps only with the chunks around it resident → D-4CXQJOFPTWSCCYRH
- [x] decision: overdue inputs fold, lateness counted on arrival, queue lead+2 → D-WOOMKLKSYA4SIZUH
- [x] decision: eye height as shared body geometry, spaced spawn columns → D-2A5WZM4ZFZPHHUAU
- [x] learning: the walk client stamps one ahead → L-A7M3MVIYH64DNZCV
- [x] learning: a loaded host's whole-binary loop proves nothing → L-EDBQ3FABVUVCSD5K
- [x] backlog: horde stepping and replication → B-AKJYSKDQR6PKSYQO
- [x] backlog: portable maths and latency stamping before prediction → B-WCS5BNFSZN6HY5B6
- [x] backlog: solidity, keys and spawn into content → B-VXMLRC5DXCKQLQL7
- [x] backlog: remote table and datagram budget → B-MNF7EVJPOPT7P4UI
- [x] backlog: tests that guard less than their names → B-SBHINB5CTBPSP2HO
- [x] commit: an unplaceable step stops; positive strafe is left; yaw steps and step reach are core constants; the UI takes keys only with buttons up, a key-up always reaches walk
- [x] perf: done: the sim no longer depends on thread speed, loads FIFO at most 6 a tick, the wait sleeps; rob1 8 walkers tick p99 0.43 ms, 0 held walking, 0 missed; bench busy p99 0.30 ms. Not done: the load-rate sweep on rob1. Gaps: the unbounded wait turns a slow pool into skipped ticks (accepted by D-EPAZAW7B2F6GAWUE), the pool grows 600 to 1000 places (4.9 to 8.2 MiB), 25 loads a crossing; all in B-2FX4KSGVN4YCPKWC, marked performance work

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-05 phase execute → finalize
