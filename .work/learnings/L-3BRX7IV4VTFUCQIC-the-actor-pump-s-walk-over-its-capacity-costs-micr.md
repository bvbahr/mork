---
date: 2026-12-11
read_if:
  - actors-pump goes over its frame share
  - a live list or other index for the actor table is proposed
refs:
  - core/tests/actor_table.rs#pump_cost
  - core/src/actors/table.rs#pump
---

# L-3BRX7IV4VTFUCQIC The actor pump's walk over its capacity costs microseconds, so it never explained actors-pump's milliseconds

## Observation
On the build host the pump's walk over every slot added about 2 µs p50 at 1024 slots for 32 actors (`pump_cost`), and the client sizes its actor table to its crowd plus remotes, so in play the walk is a few passes over a nearly full table. A capacity-sized live list kept in row order removed those microseconds and nothing measurable else (task/pump-live), and was dropped as a second index for no gain.

## Why it matters
actors-pump's worst frames on the reference machine (3.3 to 4.9 ms at 192 to 256 actors against 3 ms) lie in composing or outside the pump's walk; look there first, not at the table's walk. task/pump-worst found the p50 to be the floor clock (L-G7PS3MIVRPPJ5CTQ), the spikes still open (B-Y2USTBOURUFGQ3NX).
