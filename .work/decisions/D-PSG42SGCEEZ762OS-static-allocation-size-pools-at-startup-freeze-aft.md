---
status: accepted
importance: cornerstone
date: 2026-12-04
read_if:
  - you allocate memory, add a pool or a collection that grows
  - you set a capacity or a limit
refs:
  - server/src/block.rs
  - server/tests/allocation.rs
  - core/src/net/conditioner.rs#ConditionedSocket
---

# D-PSG42SGCEEZ762OS Static allocation: pools sized from declared capacities, frozen per block

## Context
Pools allocated once and never resized (TigerBeetle style) give predictable latency, no out-of-memory mid-session and declared bounds. But mork's content size is known only after mods load, loaded terrain scales with players, and third-party Rust crates (quinn, rapier) allocate internally.

## Decision
Everything mork owns lives in a block sized exactly from declared capacities and the loaded content, and frozen when the call that fills it returns: on the client, the blocks the client lends (D-VJ4AJBXXRDPTBKNA); on the server, the server block (D-NQZOY45L24TQMRQ7). Third-party allocation is a named, measured exception behind a boundary.

## Why
Strict no-allocation everywhere would mean writing our own transport and physics. Limiting it to the sim tick would leave the client and world store unbounded. Freezing after load captures the benefit where we control the code.

## Consequences
- Every limit is a declared capacity: players, chunk slots per held volume and per sim's reach, actors, events per step.
- A full pool is something the player can see, never a resize: the spawner rejects, or the view distance shrinks.
- Tests assert zero allocations across steady-state ticks, using a counting allocator in the Rust core and server (the server's assertions are D-NQZOY45L24TQMRQ7's) and arenas and pools in the C client.
- The client's budget is D-CBCY4M2MH23FPM7A's, checked against the sum of its blocks and arenas at each footprint.
- The link conditioner's slots are a diagnostic exception outside the declared blocks (D-5GE36AMQMQJWMP4R); no other allocation is excused by it.
