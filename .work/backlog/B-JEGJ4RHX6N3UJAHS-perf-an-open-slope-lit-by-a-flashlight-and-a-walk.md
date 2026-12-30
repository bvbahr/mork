---
created: 2026-12-30
---

# B-JEGJ4RHX6N3UJAHS perf: an open slope lit by a flashlight, and a walk with one, are not timed

## Why
Two views of the new ground have never been timed on the reference machine:

1. An open slope lit by one's own flashlight, with nothing before it. In the night run on a slope the zombies hid nearly all of it, so its 2.2 ms for the ground is only a lower bound.
2. A player who walks with the flashlight on, so that the box the beam is drawn from is built again and again.

The new light takes from the same 7 ms, so both are wanted before it.

## Done-when
- Both have a standing frame run, and terrain's p99 in each is within its 7 ms on the reference machine, or the owner has ruled

## Notes
- What is known (507250ae8 and before): a wood by night with the flashlight takes terrain 3.9 to 4.0 ms at p99, a dressed house at 4.5 m 5.63 (D-MWGTGN6IT2ARCEVZ).
- For task/air-and-sun (U-SIESWGBNCHR277AI): run them before and after its light.
