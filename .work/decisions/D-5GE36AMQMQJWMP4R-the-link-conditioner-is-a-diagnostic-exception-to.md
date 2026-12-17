---
status: accepted
importance: structural
date: 2026-12-17
read_if:
  - changing the link conditioner or its memory
  - accounting memory against the declared blocks
refs:
  - core/src/net/conditioner.rs#ConditionedSocket
---

# D-5GE36AMQMQJWMP4R The link conditioner is a diagnostic exception to static allocation

## Context
Static allocation (D-PSG42SGCEEZ762OS) says every byte mork owns comes from pools sized at startup and frozen. The link conditioner adds delay, loss and a bandwidth limit to a socket for tests, measurements and impaired demos; its packet slots are made once when a conditioned socket opens and reused, so it allocates nothing per packet, but they sit outside the declared blocks, and a retry can briefly hold two pools while the first drains.

## Decision
The link conditioner is a diagnostic exception to static allocation: its slots stay outside the declared blocks, and the declared totals exclude them whenever conditioning is on. Ordinary play leaves it off and pays nothing.

## Why
Accounting for it would change both sides' block sizing, the handling of sockets still draining and their tests, for memory only diagnostics use. The tests already hold slot reuse and release after draining, which is what the rule protects against. The cost accepted: a game that asks for conditioning runs past its declared totals by the conditioner's slots (owner, 2026-12-17, drive-calls/2026-12-17-review-63, conditioner-footprint = exception).

## Consequences
A memory total taken with conditioning on is not the declared one; compare footprints only from unconditioned runs. Any other allocation outside the blocks still needs its own exception: this one covers the conditioner alone. Should a shipped feature ever turn conditioning on for players, accounting is owed and this decision is revisited.
