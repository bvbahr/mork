---
status: accepted
importance: structural
date: 2026-12-16
read_if:
  - you change how actors are told to a client, or the Actors messages
  - you add a field to the actor record or an Actors header
  - you judge whether a client's told set is complete
refs:
  - core/src/protocol.rs#ACTORS_HEADER_BYTES
  - core/src/protocol.rs#MAX_DATAGRAM_BYTES
  - server/src/sim.rs#tell
  - server/src/actors.rs#Interest
  - core/src/predict/view.rs#crowded
---

# D-PLHL4VJV6T22U665 The told wire: a tick's actors in bounded parts of self-contained records under a byte budget, with self-stamped departures, expiry and a conservative completeness judgement

## Context
One datagram a tick could tell a client of 31 actors, every consumer took it as the whole set, and the actor record has no spare byte (L-LV4XWVD3MPHJB3NI). A horde puts hundreds of actors in one interest, within the steady downlink (D-CBCY4M2MH23FPM7A). The owner's call 4 (2026-12-15, milestone horde) set the classes and the overload policy: the lowest-priority actors leave the told set, told as departures and counted. Expiry, the per-slot watermark and the slot hold are derived from a stated loss trace.

## Decision
- A tick's actors travel in a bounded number of parts, each applicable alone, under a per-client byte budget from content that charges each part its transport envelope.
- Every record is the actor's whole state, versioned by its tick; the client acknowledges nothing for actors and expires an actor it has not heard for the horizon.
- Leaving a client's told set travels as a departure stamped with its own tick.
- The sender keeps its mandatory sends within the budget on every tick by construction, not on average.
- Bytes a tick's mandatory sends, first tellings and early departure repeats leave may repeat the word of an actor told in turn: a near player, or a zombie that hunts the client's player up close. One whose last deed began after its last word is due at once and goes first. A repeat never opens another part, is charged to no class, and is promised to nobody.
- Players near the client's player rank before zombies.
- The client trusts its told set as complete only on evidence that holds within the loss trace, and otherwise stays conservative.

## Why
- Self-contained records are what make expiry sound. A delta makes silence mean "unchanged", so a client could not expire on silence, and it needs acknowledged history per client and per actor, whose cost Space Station 14's view system shows (`research/space-station-14.md` on the shared shelf). Expiry and self-stamped departures give correctness without delivery guarantees (`research/lightyear.md`, Do not copy).
- A budget in bytes, not a count, because actors share the link with other traffic and the link is judged in bits; charging each datagram its envelope keeps the budget comparable with what is measured, while the measured gate stays the proof, since the connection carries more than these datagrams.
- A departure carries its own tick so that a late repeat removes neither the same actor told again nor a new occupant; the watermark orders it, so it needs no incarnation.
- A per-tick invariant, not an average, because departures arrive when actors leave, not when bytes are free; an average admits ticks over budget, and a late refresh would break the trace that E_t is derived from.
- Repeats are optional because the once-in-an-interval word is what expiry and completeness are derived from. A repeat replaces none of those words, so losing or omitting one breaks no guarantee. It opens no part because each part more makes the told set read incomplete more often on a lossy link.
- Repeats and the players' rank are there because the actors told seldom were the ones misplaced on a slow link (D-RCY6ZJRXVPRCO5TQ). In the same fight, 50 ms and 2 % loss each way with 24 hunters a player, they took the misplaced close pursuers from 15.1 % to 2.4, and the other player from 69.7 % to 22.9.
- Players rank first within 64 m only (the owner, 2026-12-22; 32 m in that fight), since each takes a place told every tick from the farthest of the zombies that have one.
- A deed goes first because it is seen from its age: a swing told half a second late has played out before the client draws it, and a place told late is only smoothed over.
- Completeness is judged conservatively because a false "complete" lets a predicted placement through beside an actor the client was never told of; a missed word, a dropped one, overload or a skipped period must each read as incomplete.

## Consequences
- D-X64KZJS6PXJEYSZI's actor-delta consequence is amended to this decision.
- The 31-actor floor of one datagram no longer bounds the told set, so a field more on the actor record costs budget, not the floor (L-LV4XWVD3MPHJB3NI, D-NTKW5HHXYHUXCDWG).
- The timing guarantees assume no skipped periods; a skip shrinks the expiry margin and can cost a counted pop.
- On a lossy link the told set reads incomplete more often the more parts a tick takes, which withholds predicted placements while it does.
