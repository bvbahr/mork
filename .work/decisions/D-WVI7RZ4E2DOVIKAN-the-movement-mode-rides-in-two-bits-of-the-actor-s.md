---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you add a field or a movement mode to the actor record, or change the actor's flags or last-build kind byte
  - you rely on the wire's incarnation to tell actors of one id apart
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
- A mob's chase stance rides in the last-build kind byte's unused bits rather than a byte of its own.

## Why
- Of the learning's three ways, a smaller field elsewhere costs nothing a player sees: a second datagram splits every snapshot, and a lower floor shrinks the crowd a client is told of.
- The incarnation is the field that can give bits. A stale id reaches a new actor only when a client hears nothing of a slot while it is given to 32 actors in turn, so a client stalled at least 32 ticks while that slot churns; and what it then gets wrong is cosmetic: it draws the new actor, of the same kind, as the old one carried on (`capi/src/remotes.rs`).
- The last-build kind byte has unused bits beyond its build tags. A mob's chase stance, which a client cannot infer from movement and which lets a player tell being hunted from being passed by, takes one of them instead of growing the record past the datagram floor; the rest stay the reserve should the record need bits again.

## Consequences
- The flags byte is full: grounded, mode, incarnation (1 + 2 + 5).
- Three modes take three of the four values (walk, fly and, since task/devtools-noclip, fly_through); one more fits.
- B-DB445PHF25GQVI2G's wrapping incarnation wraps four times sooner.
