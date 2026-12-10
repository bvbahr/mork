---
created: 2026-12-05
---

# B-AKJYSKDQR6PKSYQO Step and replicate actors that are not players, for the horde

## Why
The milestone's zombie and the horde after it need actors that are not players to step and replicate, and neither path carries them yet.

## Notes
- Only seats step: actors that are not players never run the movement step, and residency holds chunks only around players.
- Replication sends every actor's full state every tick, at most `protocol::MAX_ACTORS` a datagram, already at its assert's floor with no room for another actor byte (L-LV4XWVD3MPHJB3NI); that cannot carry a horde.
