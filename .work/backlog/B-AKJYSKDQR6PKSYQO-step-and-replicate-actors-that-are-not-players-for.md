---
created: 2026-12-05
priority: '4'
---

# B-AKJYSKDQR6PKSYQO Scale non-player actor stepping and replication to the horde

## Why
The zombie tracer steps and replicates mobs. The horde still needs activity tiers outside player-held ground and replication that fits the actor datagram.

## Notes
- Replication sends every actor's full state every tick, at most `protocol::MAX_ACTORS` a datagram, already at its assert's floor with no room for another actor byte (L-LV4XWVD3MPHJB3NI); that cannot carry a horde.
- Prerequisites: B-DB445PHF25GQVI2G (wrapping wire identities for actors) and B-2A7BOWBMRMBGMAOP (per-player bandwidth budget held in a test) land first; both say before mobs scale.
