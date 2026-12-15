---
date: 2026-12-15
read_if:
  - writing a test helper that waits for the next tick
  - a loss test hangs
refs:
  - server/tests/scenarios/walk.rs#lose_each_stream_of_the_tick
---

# L-7FEULKQ37BFU3TO2 A test that loses a tick-bearing datagram waits on the clock, not on that datagram's counter

## Observation
A test helper that waited for "the next tick" on the Tick datagram's counter hung when a test dropped that datagram, although the actors frames went on carrying the clock the walk claims on.

## Why it matters
A test waits on the clock the code under test reads, which every tick-bearing datagram moves, not on one datagram's counter; otherwise a loss test tests its own helper.
