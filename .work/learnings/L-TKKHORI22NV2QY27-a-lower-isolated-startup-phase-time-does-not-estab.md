---
date: 2026-12-11
read_if:
  - you judge or optimise a startup phase from its mark alone
  - a startup phase's time moved after work before it moved
refs:
  - client/src/launch.c#host_hold_content
---

# L-TKKHORI22NV2QY27 A lower isolated startup phase time does not establish a lower startup cost or its cause

## Observation
Preconditioning the heap made the startup `content-footprint` mark lower and steady on the reference machine (11.7 to 12.1 ms against 13.0, 15.4 and 39.9 ms without, three interleaved pairs at 451f785a), yet the run did not reproduce the delta it was meant to explain.

## Why it matters
The intervention also changes allocator state and warms the process, and a phase mark moves when work before it moves, so a startup optimisation is judged by launch-to-first-frame including its preparatory work, never by one mark.
