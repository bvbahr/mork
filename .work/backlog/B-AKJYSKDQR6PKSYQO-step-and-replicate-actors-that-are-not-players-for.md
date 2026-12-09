---
created: 2026-12-05
---

# B-AKJYSKDQR6PKSYQO Step and replicate actors that are not players, for the horde

## Why
The milestone's zombie and the horde after it need actors that are not players to step and replicate, and neither path carries them yet.

## Notes
- Only seats step: actors that are not players never run the movement step, and residency holds chunks only around players.
- Replication sends every actor's full state every tick, at most 35 actors a datagram (`MAX_ACTORS`, core/src/protocol.rs, with pitch's 2 bytes); that cannot carry a horde.
