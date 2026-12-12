---
date: 2026-12-12
read_if:
  - interpreting the players trial or sizing a server
refs:
  - server/tests/world.rs#players_limit
  - server/tests/support/mod.rs#steady_budget
---

# L-HCXSALLYTM3ABDL4 Bandwidth set the same players boundary on both machines

## Observation
At 85ccf750cb the all-in-view players trial sent the busiest player the same steady rate at each tested rung on both machines, from 80 to 279 kbit/s. At 16 it was 210, at 24 it was 279 against 256. Even the slower machine's tick p99 at 24 was at most 1.2 of 8 ms.

## Why it matters
Faster ticks alone would not raise this boundary. It depends on replication, visibility and the provisional rate budget (B-2A7BOWBMRMBGMAOP). Sixteen is the highest tested pass, not an exact ceiling or a change to the owner's eight-seat sizing.
