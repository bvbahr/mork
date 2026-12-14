---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you add work that passes between the sim, generation threads and network tasks
  - you change how a client's wants are admitted or answered
  - you size a client's answer slots or chunk buffers
refs:
  - server/src/lane.rs#AnswerSlot
  - server/src/lane.rs#ChunkBuffer
  - server/src/sim.rs
  - server/src/generation.rs
---

# D-6DMUI2ZACVTNRVOB A server's answer slot says by its phase whose it is, and a want waits for a free one

## Context
D-NQZOY45L24TQMRQ7 gives each client a fixed number of answer slots, freed when the answer is on the wire. Each slot passes between three kinds of thread, and the first cut coalesced wants in a queue that grew.

## Decision
A slot's phase names its one owner at every step: free (the sim fills it), queued (a generation thread builds it), deliver (the network task sends it), done (the sim learns its hash and frees it). A generation thread hands its answer straight to the network task. A want that finds no free slot is held in the sim, and the client's control stream pushes back behind it; inputs travel on their own stream (D-NQZOY45L24TQMRQ7), so a held want never delays a step. A client's leaving is a flag on its lane that the sim reads before its ring. An answer that carries a chunk's blocks (an edited chunk, a chunk asked for whole) borrows one of the lane's chunk buffers, a smaller pool of its own (capacity.chunk_answers_in_flight, at most the answer slots), and whoever holds the answer holds the buffer until it is sent or dropped.

## Why
One owner per phase keeps each slot's lock uncontended, and handing an answer straight to the wire keeps a chunk from waiting for a tick boundary. Holding the want ties generation to that client's link, so a slow client slows only itself. A leave behind a full ring would never be read, and the seat would be lost. Most answers carry only a chunk's state, a few dozen bytes, so a chunk-sized buffer in every slot spent most of the server block on room never used once the slots were raised for joining speed; a pool of its own sizes the two for what each carries.

## Consequences
A client gets at most its answer slots' worth of new wants per tick, and the tick's answers are bounded across clients by the server-wide budget (D-GMUQHCL2EVCVVUDV). A buffer must come back on every path out of an answer, a dropped send included, or the pool shrinks for good; the hostile allocation test holds that. When a subscription learns its base hash depends on delivery timing; it changes which digests go out, never the world.
