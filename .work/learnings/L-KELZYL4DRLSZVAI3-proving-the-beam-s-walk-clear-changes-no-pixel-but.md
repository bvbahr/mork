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
A proof that skips work is worth what the ground lets it prove, and a flat bench shows its best case: 3.77 ms of 4 there was 4.73 on 0.5 m steps. So the bench stands on steps now, and the walk runs for each limb and no longer for each pixel (D-3X5JCTHQJTKKMLS6): 3.07 ms on those steps.
