---
date: 2026-12-12
read_if:
  - writing a Sim unit test that moves actors across chunk boundaries
  - a Sim test hangs in take_in or loads.wait_built
refs:
  - server/src/residency.rs#take_in
  - server/src/residency.rs#wait_built
  - server/src/sim.rs
---

# L-A3VHIF2HAHSQ2D2Z A single-threaded Sim test that crosses chunks must drain the jobs queue each tick

## Observation
A residency load falls due `load_ticks` after it is queued, and taking it in waits for its chunk to be built. In a unit test no generation thread runs, so nothing builds the chunk unless the test itself drains the shared jobs into the loads' build on every tick. Without that drain the test hangs rather than failing.

## Why it matters
A hang gives no assertion to read, and it shows only when an actor first crosses a chunk boundary, ticks after the cause. It stops being true if the tests get a build thread of their own, or if residency stops waiting on a built chunk.
