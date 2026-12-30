---
date: 2026-12-28
read_if:
  - you test a bound or a reach with random walks or seeds
refs:
  - core/src/replica/square_waits.rs
---

# L-IEZKAYZMQTAU6UMO A random walk that tests a limit has to show that it came near it

## Observation
A small model of the server walked players at random to show that a client never waits for a square of the map in a way the server doesn't. It had one reach wrong, and none of 200 seeds noticed: its players never stood between 14 and 40 chunks from the other square, which is where the reach decides anything.

## Why it matters
The number of seeds says nothing about whether the walk was ever where the limit bites. Have the walk count how often it came near the limit, on both sides, and fail where it didn't. Then put the limit wrong once and see it fail (L-47SSAV2HZOWR7GQS).
