---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The sim runs on its own OS thread at the content's tick rate against a monotonic deadline; an overrun period is counted, not simulated; nothing off the sim thread touches sim state
  - Each client has a fixed input ring and outbox; a full ring pushes back on that client's control stream, a full outbox drops that client's datagrams for the tick, each counted; the peers lock is gone and stats are atomics
  - Joins, leaves, wants and subscriptions are inputs applied at tick boundaries by rotating client slot, then by sequence; a join takes a free slot or is refused with a reason
  - Chunks are generated, hashed and encoded on a fixed pool into per-client answer slots, in place of spawn_blocking
  - One server block is sized at start from server content's declared capacities (8 players at a 128 m view), frozen when start returns, its total stated; running out of a table is a refusal
  - The counting-allocator test asserts no allocation on the sim and generation threads in steady ticks with two clients moving and wanting, no net growth on the network runtime, none across a join and leave that reuse a slot, and a footprint equal to the declared capacities
  - mise run test passes within its budget; the stamped rob1 world and bench runs report tick p99 against 8 ms and the block's total
---

# slice/reshape

## Purpose
The world server takes D-NQZOY45L24TQMRQ7's shape before slice 6b puts movement and edits into its tick

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-MUUEVTDCI6YLCOR6 Reshape the world server to the sim thread, per-client queues and one frozen block

### Why
TODO: the need or problem, and who has it.

### Notes
perf. Before slice 6b, per D-NQZOY45L24TQMRQ7: the sim on its own thread at a fixed wall-clock tick with overruns counted; per-client input rings and outboxes in place of the peers lock, stats as atomics; subscriptions and want queues in the sim, every input ordered at tick boundaries by rotating slot and sequence; a fixed generation pool with per-client answer slots in place of spawn_blocking; one server block sized from new server-content capacities and frozen at start, joins refused when full. Probably a slice of its own; the counting-allocator test from the instruments task asserts the decision's four checks.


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
