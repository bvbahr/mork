---
date: 2026-12-23
read_if:
  - making a lit actor's draw cheaper in the carried beam
  - judging crowd-d256-night-near-lit
refs:
  - client/src/actors_cull.h
  - tools/harness/src/frame_gates.rs
---

# L-KELZYL4DRLSZVAI3 Proving the beam's walk clear changes no pixel, but what it saves falls with rough ground

## Observation
On the reference machine the beam's walk was 0.97 ms of the lit near crowd's 4.95 ms, culling 0.78, overdraw 0.46. An actor whose box is proved clear of blocks skips the walk, and 691 frames drawn both ways had no differing pixel. The proof holds for every zombie on flat ground, 52 % on 0.5 m steps and 33 % on 1 m steps.

## Why it matters
The bench is flat, so its 3.77 ms of 4 is the best case: culling alone leaves 4.12. A horde on uneven ground can still pass the share.
