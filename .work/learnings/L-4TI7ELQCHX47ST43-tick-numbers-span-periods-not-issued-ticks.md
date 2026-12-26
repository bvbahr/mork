---
date: 2026-12-12
read_if:
  - you infer datagram loss or sim steps from tick numbers
  - you spread work in the sim over several ticks
refs:
  - server/src/sim.rs#TickHistory
  - server/src/server.rs#ticks_issued
  - server/tests/scenarios/link.rs#a_client_joins_hears_the_ticks_and_leaves_cleanly
---

# L-4TI7ELQCHX47ST43 Tick numbers span periods, not issued ticks

## Observation
An overrun can advance the tick number past a period in which the sim never stepped and no datagram was due. A gap therefore need not mean loss.

## Why it matters
Only ticks issued in the observed interval belong in the comparison. Identical lifetime missed-tick totals can put the skip inside or outside that interval; subtracting the total can excuse real loss. Expired history leaves the count unknown.

Work shared out by the tick's number starves some of its takers for good on a server that misses every other tick, since half the numbers never come. Share it out by a count of the ticks that ran.
