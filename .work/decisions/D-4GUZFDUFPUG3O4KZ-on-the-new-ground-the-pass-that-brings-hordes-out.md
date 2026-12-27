---
status: accepted
importance: structural
date: 2026-12-27
read_if:
  - you bound what the simulation does in a tick on the new ground
  - you change where or when zombies come out of a horde
refs:
  - server/src/sim/herds/unfold.rs#MAX_READS_PER_TICK
---

# D-4GUZFDUFPUG3O4KZ On the new ground the pass that brings hordes out pays in measured costs, and a try it cannot finish is held over ticks

## Context
On the old ground the coming-out pass counts the voxels it reads, and that count says what a tick costs. On the new ground a try asks for whole chunks and columns of plants, from 6 to 172 microseconds each, and the same count let a tick over a town take 3.5 ms of its 0.5.

## Decision
On the new ground the pass pays for each part of its work before doing it, in units of about a microsecond on the reference machine, taken from that machine's 99th percentiles. A try that the rest of a tick cannot pay for is held, with what it has built, and goes on in the next tick. No clock is read.

## Why
- A clock in the pass would make what a tick does depend on the machine and its load, and two runs of one world would differ (D-276Z5EFVMZJ73CIW).
- Reading voxels says nothing when the work is building chunks: a try over ready ground and one that builds eight houses' chunks read alike.
- A lower limit on tries alone would starve a horde over a cold town, where a single spot can cost more than a tick has. Holding the try lets every spot be reached. In front of a new horde it costs some ticks, which no player sees.
- One count for both grounds was rejected: the old ground's figures and placements would change for nothing.

## Consequences
- The prices are figures of one machine and one content. When a chunk with a house gets much dearer, `herd_unfold::bench` shows it and the price is set anew.
- A held try's chunks and plants stay in the cache that the far zombies' turns use too.
