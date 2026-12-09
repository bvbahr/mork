---
date: 2026-12-08
read_if:
  - a test asserts a tick percentile with in-process clients
  - you need to tell a slow tick's own CPU time from its wait for a CPU
refs:
  - server/tests/world.rs#eight_players_opening_their_view_distances_at_once_keep_the_tick_rate
  - server/src/stats.rs#ServerStats
  - server/tests/support/mod.rs#assert_tick_budget
---

# L-2F3F3OPZ7SQ2PKS6 A wall-time tick percentile in a test that runs its own clients measures the scheduler

## Observation
Eight simultaneous joins read a tick p99 of 5.4 ms on rob1 and 0.8 to 15 ms locally, over a few dozen ticks, while the test's eight in-process clients ran on the same cores as the sim. /proc/thread-self/schedstat splits a thread's time into time on a CPU and time waiting in the run queue, which named the slow ticks as waits, not work, with no new dependency.

## Why it matters
A wall-time percentile in such a test judges the scheduler, not the sim. The tick budget is therefore judged on the sim thread's CPU time (`busy_cpu`, D-CBCY4M2MH23FPM7A), which leaves out the run-queue wait, with wall time reported beside it; a slow wall tick is diagnosed by its CPU time against its wait before its code is blamed.
