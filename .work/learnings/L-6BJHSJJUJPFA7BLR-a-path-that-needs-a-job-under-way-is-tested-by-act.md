---
date: 2026-12-05
read_if:
  - you test what happens to a worker job whose owner goes away
  - a scenario meant to stress cancellation reports that nothing was cancelled
refs:
  - core/src/replica.rs#Replica
---

# L-6BJHSJJUJPFA7BLR A path that needs a job under way is tested by acting between its request and the next pump, not by racing the workers

## Observation
The interest slice let chunks go while jobs for them might be running, and its scenario moved where it looked from faster than the chunks within its view distance could arrive in order to reach those paths. It reached them almost never: the chunk farthest outside the view distance is the oldest and long finished, the server answers a tick after the ask, and a job takes under a millisecond, so a chunk let go was either done or not yet answered. A completion is only taken by the API thread's pump, so a test that requests a job and lets its owner go before the next pump meets the orphan every time, whatever the worker has done by then. A counter of orphaned jobs in the stats is what showed the scenario was not covering them.

## Why it matters
A stress test that passes without touching the code it was written for reads as evidence it is not. Count what a test is meant to provoke before trusting it.
