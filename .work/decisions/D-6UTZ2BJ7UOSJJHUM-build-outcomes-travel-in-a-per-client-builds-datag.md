---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - you change how the server tells a client what became of its builds
  - you add a field to the Actors header or a per-client datagram
  - a predicted build's outcome is missed
refs:
  - core/src/protocol.rs#BUILD_OUTCOME_REPEATS
  - core/src/protocol.rs#BUILD_OUTCOME_RING
  - core/src/protocol.rs#MAX_BUILD_OUTCOMES
  - core/src/protocol.rs#BuildOutcome
  - server/src/pilot.rs#OutcomeRing
  - server/src/sim.rs#tell
  - core/src/predict.rs#Predictor::on_build_outcome
---

# D-6UTZ2BJ7UOSJJHUM Build outcomes travel in a per-client Builds datagram repeated for a fixed count of ticks, with dropped and refused builds as spans

## Context
A predicted build has to be resolved exactly. With two builds in flight, inferring an outcome from the Actors header's one applied and one refused sequence, or from the own actor's last build, is ambiguous. The Actors datagram, one a tick then, had no byte to spare at 31 actors (L-LV4XWVD3MPHJB3NI); the told wire's parts came later (D-PLHL4VJV6T22U665). A stall can drop every build of a whole lead in one tick.

## Decision
The server tells each client what became of its builds, as that player's private state, in a datagram of its own. Each outcome is repeated for a fixed number of ticks set in code beside the datagram. A dropped or refused run of builds travels as one span.

## Why
- An Actors header register would need a byte that is not there. Dropping to 30 actors to make room is a decision of its own, for something a separate datagram carries anyway.
- The control stream puts outcomes behind chunk answers, on the slowest path the client has. A reliable stream adds transport, and one lost packet waits out a retransmit timeout.
- Repeating until the client acknowledges in its input is exact, but it changes the wire twice (the input too), and a client that stops sending inputs is repeated to forever. A fixed count is bounded. Missing all its repeats is rare enough to treat as "missed" and leave to the replica.
- Carrying the repeat count in server content through Welcome would be a second wire change for a value no game tunes. Both ends must agree on it, so it is a mechanism constant.
- One entry per dropped or refused build would overflow any ring a fixed repeat count allows when a stall drops the whole lead. Spans keep the honest worst case at two entries a tick, so the per-seat ring stays small and fixed, and a compile-time check holds it under what one datagram carries.

## Consequences
- Nothing is sent on a tick with no recent outcome. When active, the datagram is queued before Actors, so a frame that covers a build has usually been preceded by its outcome.
- A client that makes more spans than the ring holds loses the oldest, and treats them as missed. That is safe because correctness never rests on an outcome arriving (D-LDJ3B6AJMREL5QJO).
- The outcome ring belongs to the seat: it survives a restart of the same player and is cleared for a new one.
- Reordering can make a late outcome read as missed. This is harmless and counted.
