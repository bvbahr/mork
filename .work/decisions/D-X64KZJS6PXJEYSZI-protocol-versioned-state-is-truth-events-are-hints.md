---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you design a network message, replication, persistence or a client cache
  - you consider an event log as stored truth
refs:
  - core/src/protocol.rs
  - core/src/replica.rs
---

# D-X64KZJS6PXJEYSZI Protocol: versioned state is truth, events are hints; derived data never networked or saved

## Context
A procedural world with persistent edits can be replicated as full state or as an event stream. Full state heals itself after loss and makes late joins trivial, but costs bandwidth. Events are compact and say why something changed, but a gap corrupts everything after it. No Man's Sky stored terrain edits as a replayed operation log, and the log grew until it had to be capped.

## Decision
Each subject (a chunk, an actor, a player's private state) is replicated as versioned state. Ordered events are a fast path carrying the version they move to, and a client that sees a gap refetches the state. Persistence stores state, never operation logs. Derived data (light, meshes, untouched terrain) is never sent or saved.

## Why
State is robust and bounded. Events give clients the causes (who broke the door), which presentation needs. Rebuilding derived data on the receiving side keeps the protocol and saves small, and nothing derived can fall out of step.

## Consequences
- Untouched chunks are generated on the client and checked against the server's hash. Edited chunks travel as a difference from the generated terrain, cached on the client in a bounded cache keyed by version.
- Actors travel as self-contained records, each the actor's whole state versioned by its tick, at a priority-driven rate per client, and a client expires an actor it has not heard for the expiry horizon; leaving a client's told set travels as state with its own tick (D-PLHL4VJV6T22U665, amended 2026-12-16 from deltas against an acknowledged baseline: a delta makes silence mean "unchanged", which expiry cannot have, and needs acknowledged history per client and actor). Intents carry sequence numbers that the server acknowledges or refuses, so a refused prediction always rolls back.
- The sim runs at 30 Hz as the starting point.
- Skylight column heights are the one derived value networked, as versioned state of their own (D-IS7LJOMNXTXGBNBB, under D-DN5S2O3ILYK6OQWP): a client cannot rebuild them from the chunks it holds.
- An actor's last build, which others see as a strike, travels as state with its age, not as an event (D-N6QU5CUSP5XM562R).
- The outcomes of a player's own builds are a hint repeated a fixed number of ticks (D-6UTZ2BJ7UOSJJHUM); the replica stays the truth a predicted build hands over to.
