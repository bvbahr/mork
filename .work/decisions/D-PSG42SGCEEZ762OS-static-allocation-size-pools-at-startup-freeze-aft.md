---
status: accepted
date: 2026-12-04
read_if:
  - you allocate memory, add a pool or a collection that grows
  - you set a capacity or a limit
refs:
---

# D-PSG42SGCEEZ762OS Static allocation: size pools at startup, freeze after content loads

## Context
Pools allocated once and never resized (TigerBeetle style) give predictable latency, no out-of-memory mid-session and declared bounds. But mork's content size is known only after mods load, loaded terrain scales with players, and third-party Rust crates (quinn, rapier) allocate internally.

## Decision
Everything mork owns is allocated in phases (init, load content, size pools), then frozen. Each pool is its estimate plus N%, clamped to a set share of total system memory. Third-party allocation is a named, measured exception behind a boundary.

## Why
Strict no-allocation everywhere would mean writing our own transport and physics. Limiting it to the sim tick would leave the client and world store unbounded. Freezing after load captures the benefit where we control the code.

## Consequences
- Every limit is a declared capacity: players, chunk slots per interest volume, actors, events per step.
- Running out of a pool is a refusal the player can see, never a resize: the spawner refuses, or the interest volume shrinks.
- Tests assert zero allocations across steady-state ticks, using a counting allocator in the Rust core and arenas and pools in the C client.
- The reference machine's integrated GPU shares system RAM, so the client's budget comes from what turd1 measures.
