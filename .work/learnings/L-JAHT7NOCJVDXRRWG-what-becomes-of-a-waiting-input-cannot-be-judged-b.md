---
date: 2026-12-23
read_if:
  - you fold, drop or give a share of the queue to inputs that wait for their tick
refs:
  - server/src/pilot.rs#Pilot::receive
---

# L-JAHT7NOCJVDXRRWG What becomes of a waiting input cannot be judged by when it is due to apply

## Observation
A version of the late-builds change gave builds and other inputs shares of the queue of their own, judged on arrival by the tick at which each would apply. It closed the review's finding and brought two faults of the same weight, and was reverted.

## Why it matters
A stall, or a queue draining one build a tick, moves the tick at which an input applies after it was judged. A rule for the queue has to hold for what is in it now, whatever the pilot does next.
