---
date: 2026-12-08
read_if:
  - a test asserts a tick percentile with in-process clients
  - you need to tell a slow tick's own CPU time from its wait for a CPU
refs:
  - server/tests/world.rs#a_join_among_seven_idle_players_misses_no_tick
  - server/src/stats.rs#ServerStats
---

# L-2F3F3OPZ7SQ2PKS6 A wall-time tick percentile in a test that runs its own clients measures the scheduler

## Observation
Eight simultaneous joins read a tick p99 of 5.4 ms on rob1 and 0.8 to 15 ms locally, over a few dozen ticks, while the test's eight in-process clients ran on the same cores as the sim. /proc/thread-self/schedstat splits a thread's time into time on a CPU and time waiting in the run queue, which named the slow ticks as waits, not work, with no new dependency.

## Why it matters
Such a test asserts what the sim controls (no missed tick), not a wall-time percentile, and the budget's percentile is judged on rob1's measured runs. A slow tick is diagnosed by its on-CPU time against its run-queue wait before its code is blamed.
