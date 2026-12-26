---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you add a field or a movement mode to the actor record, or change the actor's flags or the kind byte of its last deed
  - you rely on the wire's incarnation to tell actors of one id apart (the server does not, it holds the full generation)
refs:
  - core/src/protocol.rs#INCARNATIONS
  - core/src/protocol.rs#CHASE_FLAG
  - core/src/movement.rs#MorkMovementMode
---

# D-WVI7RZ4E2DOVIKAN The movement mode rides in two bits of the actor's flags byte; the incarnation narrows to five bits

## Context
task/devtools-tracer added a movement mode to the actor's state, which every actor in the actors snapshot carries, while the actor record is at the datagram's limit (L-LV4XWVD3MPHJB3NI): a byte more lowers MAX_ACTORS below its floor.

## Decision
- The movement mode rides in two bits of the actor's flags byte, not a byte of its own, beside the grounded bit.
- The incarnation keeps the byte's other five bits: 32 incarnations of an id told apart, where it had 128.
- The mode bits hold four modes; a fifth needs this decision again.
- A mob's chase stance rides in an unused bit of the last deed's kind byte rather than a byte of its own.

## Why
- Of the learning's three ways, a smaller field elsewhere costs nothing a player sees: a second datagram splits every snapshot, and a lower floor shrinks the crowd a client is told of.
- The incarnation is the field that can give bits. It is the wire's five-bit projection of the server's full generation (`ActorHandle`), which is what the server guards stale handles by, so narrowing it costs the server nothing. A client can confuse a new actor with the old one only when it hears nothing of a slot while it is given to 32 actors in turn; since the told wire (D-PLHL4VJV6T22U665) the server holds a freed slot for the expiry horizon and the client retires a body whose word comes past that horizon, so a stall past the horizon does not let the new actor pass for the old one: the client retires the old body and its light before comparing incarnations (`capi/src/told.rs`, `capi/src/state.rs#retire_told`). Since even one reuse requires more than the expiry horizon, a wrapped incarnation cannot cause that confusion under the told wire.
- The last deed's kind byte has unused bits beyond the tags of its three kinds, two builds and a swing. A mob's chase stance, which a client cannot infer from movement and which lets a player tell being hunted from being passed by, takes one of them instead of growing the record past the datagram floor; the rest stay the reserve should the record need bits again.

## Consequences
- The flags byte is full: grounded, mode, incarnation (1 + 2 + 5).
- All four values are taken: walk, fly, fly_through and climb. The next mode, a vault perhaps (B-5KNTTHYPVXJ4CNQU), needs this decision again.
- The wire's incarnation wraps four times sooner than it would at seven bits; the server's identity is unaffected.
