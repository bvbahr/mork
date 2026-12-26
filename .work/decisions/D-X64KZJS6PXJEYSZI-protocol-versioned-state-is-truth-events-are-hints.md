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
- Untouched chunks are generated on the client and checked against the server's hash. An edited chunk's answer is the whole chunk, raw or as runs of equal voxels, and needs no generated base; later edits follow it as sections of single changes (amended 2026-12-23).
- Actors travel as self-contained versioned records, expired on silence, not as deltas against an acknowledged baseline: a delta makes silence mean "unchanged", which expiry cannot have (D-PLHL4VJV6T22U665; amended 2026-12-16). Intents carry sequence numbers that the server acknowledges or refuses, so a refused prediction always rolls back.
- The sim runs at 30 Hz as the starting point.
- Skylight column heights are the one derived value networked, as versioned state of their own (D-IS7LJOMNXTXGBNBB, under D-DN5S2O3ILYK6OQWP): a client cannot rebuild them from the chunks it holds.
- An actor's last deed, a player's build or a mob's swing, which others see as a strike, travels as state with its age, not as an event (D-N6QU5CUSP5XM562R).
- The outcomes of a player's own builds are a hint repeated a fixed number of ticks (D-6UTZ2BJ7UOSJJHUM); the replica stays the truth a predicted build hands over to.
- How far a damaged block has cracked is told although it follows from its damage, because the damage never leaves the server and a client cannot work it out. Only the stage goes out, for a bounded number of blocks near each player, and it counts only for the chunk version it names. It is an indication: silence takes the crack away and never changes the block, whose breaking is an edit like any other (D-3SOHCVQ423MB7P2D; amended 2026-12-25).
