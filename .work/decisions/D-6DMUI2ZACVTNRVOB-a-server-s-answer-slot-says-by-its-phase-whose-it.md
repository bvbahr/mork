---
status: accepted
date: 2026-12-04
read_if:
  - you add work that passes between the sim, generation threads and network tasks
  - you change how a client's wants are admitted or answered
refs:
  - server/src/lane.rs#AnswerSlot
  - server/src/sim.rs
  - server/src/generation.rs
---

# D-6DMUI2ZACVTNRVOB A server's answer slot says by its phase whose it is, and a want waits for a free one

## Context
D-NQZOY45L24TQMRQ7 gives each client a fixed number of answer slots, freed when the answer is on the wire. Each slot passes between three kinds of thread, and the first cut coalesced wants in a queue that grew.

## Decision
A slot's phase names its one owner at every step: free (the sim fills it), queued (a generation thread builds it), deliver (the network task sends it), done (the sim learns its hash and frees it). A generation thread hands its answer straight to the network task. A want that finds no free slot is held in the sim, and the client's control stream pushes back behind it; inputs travel on their own stream (D-NQZOY45L24TQMRQ7), so a held want never delays a step. A client's leaving is a flag on its lane that the sim reads before its ring.

## Why
One owner per phase keeps each slot's lock uncontended, and handing an answer straight to the wire keeps a chunk from waiting for a tick boundary. Holding the want ties generation to that client's link, so a slow client slows only itself. A leave behind a full ring would never be read, and the seat would be lost.

## Consequences
A client gets at most its answer slots' worth of new wants per tick. When a subscription learns its base hash depends on delivery timing; it changes which digests go out, never the world.
