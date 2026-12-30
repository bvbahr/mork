---
date: 2026-12-29
read_if:
  - players or vehicles halt because chunks are not held yet
  - you want to raise the loads a tick, or ask for chunks farther ahead
refs:
  - server/src/residency.rs#loads_per_tick
  - server/tests/world/driver_halts.rs
---

# L-RB2IVZ3K4XJYP7FM Players at speed wait for their place in the load queue, not for the loads

## Observation
In the bench of players at speed (`driver_halts::bench`, new ground, 6 loads a tick, a load held 2 ticks after it is sent) every waited tick was for a chunk that had been in reach for a while and stood in the queue behind others: 22 ticks at the median with eight drivers, of whom each load of their own went behind eight of the others'. Nothing was late once it was sent, and one driver at 20 m/s needs about 3.2 loads a tick, so two fill the cap by themselves.

What removed the halts for two drivers beside players who come back (6.3 % of ticks to none) was to wait for fewer chunks, the ones the step reads, not to load more. A higher cap has little to give: with `loads_in_flight` 16 and 2 ticks a load, no more than about 7.5 a tick can go, and each costs the siege's tick.

## Why it matters
Who waits for ground at speed is short of a place in the queue, not of worker time or of reach. Asking farther ahead lengthens the queue. What is asked for, and in what order, is where the ticks are.
