---
status: proposed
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

# D-PLHL4VJV6T22U665 The told wire: a tick's actors in bounded parts of self-contained records under a byte budget, with self-stamped departures, expiry and a completeness window

## Context
A client was told at most the nearest 31 actors a tick in one `Actors` datagram, which every consumer took as the whole set, and the actor record has no spare byte (L-LV4XWVD3MPHJB3NI). A horde puts hundreds of actors in one interest, within the 500 kbit/s steady downlink (D-CBCY4M2MH23FPM7A). The owner's call 4 (2026-12-15, milestone horde) set the classes: the own actor and K others every tick, every other told actor within 0.5 s, and under overload the lowest-priority actors leave the told set, told as departures and counted. Expiry, the per-slot watermark and the slot reuse bound are derived from a stated loss trace: up to L consecutive lost updates of one actor, any loss of departures, and a bounded delay.

## Decision
- A tick's actors travel in a bounded number of parts under a per-client byte budget from content, charged in wire bytes. Each part is applicable alone and carries its tick, which versions every record in it. The first part alone carries the client's own state, the own actor and the K others told every tick.
- Every actor record is the actor's whole state, never a delta, and the client acknowledges no server tick for actors; an actor unheard past the expiry horizon is expired.
- Leaving a client's told set travels as a departure stamped with its own tick, repeated at the floor interval until re-told or the horizon ends.
- Each part names its index and the tick's last; the first part's flags say whether the interest holds actors outside the told set and whether overload is shedding. The client judges its told set complete only when it heard every part of the last floor interval's ticks and none of them flagged untold actors.

## Why
- Self-contained records are what makes expiry sound: a delta makes silence mean "unchanged", so a client could not expire on silence, and it needs per-client, per-actor acknowledged history, which Space Station 14's view system shows the cost of (`research/space-station-14.md` on the shared shelf). Expiry and a self-stamped departure give correctness without delivery guarantees, so nothing needs to be acknowledged (`research/lightyear.md`, Do not copy).
- A byte budget, not a count, because actors are not the only traffic and the downlink is judged in bits. Charging the transport's per-datagram bound makes the budget comparable with the measured downlink, so the steady downlink is bounded by construction whatever the crowd.
- Own and K in the first part keep the header and the own actor one sample, as before, and put every every-tick obligation in one datagram, so one lost datagram costs those at most a tick.
- A departure carries its own tick so a late repeat removes neither a re-entered actor nor a new occupant; it needs no incarnation, since the watermark orders it. Its age fits a byte because repeats end within the horizon.
- The completeness window costs two header bytes a tick and needs no membership digest or omission count: every member is sent at least once in any floor interval, so a whole window covers first tells lost earlier, and a ghost it misses only makes placement more conservative.
- The mandatory traffic fits the shipped budget at the milestone's 256 even when every deadline and departure coincides, so overload is a backstop past about 332 actors in one interest, not a regime the target runs in.

## Consequences
- D-X64KZJS6PXJEYSZI's actor-delta consequence is amended to this decision.
- The 31-actor floor of one datagram no longer bounds the told set, so a field more on the actor record costs budget, not the floor (L-LV4XWVD3MPHJB3NI, D-NTKW5HHXYHUXCDWG).
- A skipped tick number reads as a missing part, so the told set reads incomplete for a floor interval after an overrun.
- On a lossy link the window reads incomplete more often the more parts a tick takes, which withholds predicted placements while it does.
