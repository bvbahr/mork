---
date: 2026-12-08
read_if:
  - you add work the sim does for each chunk answer or each claim of an answer slot
  - a tick spikes while many clients ask for chunks
refs:
  - server/src/sim.rs#take_all_asks
  - server/src/lane.rs#free_answer
---

# L-5CVFCGR2T44F2Q76 The sim's work per answer is microseconds on rob1, so a tick can start only a few thousand answers

## Observation
On rob1's powersave governor, starting an answer costs the sim about 2 us of CPU; eight clients joining at once started about 2,500 answers in one tick and took it past its 8 ms. Before a7d3f59 the sim scanned a client's answer slots for a free one twice a claim, linearly, which cost about 400 us on the busiest tick.

## Why it matters
Per-answer cost multiplies by every answer a tick starts, so the number started needs a bound of its own (the answers budget, D-GMUQHCL2EVCVVUDV), and a scan per claim is paid thousands of times a tick: claim-path work is costed at that count, not once.
