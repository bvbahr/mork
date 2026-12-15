---
date: 2026-12-15
read_if:
  - changing the step's heading maths or anything the cross-host pin covers
refs:
  - core/src/movement.rs#heading_sin_cos
  - core/src/movement.rs#the_step_is_pinned_across_builds
---

# L-E5AAIB34ONQEFPQV A portable heading: reduce the integer yaw to the first eighth-turn, a fixed Taylor series in f64, round once

## Observation
The step's heading had to give the same bits on every host without the platform's sin and cos. Reducing the integer yaw by quadrant and reflection into the first eighth-turn, then a fixed-order Taylor series in f64 rounded once to f32, gives the correctly rounded binary32 for every one of the 65536 headings: an independent oracle at 256 bits agreed on all of them, cardinals exact.

## Why it matters
A portable heading needs no generated table and no host trig; reduce first, evaluate in a wider type, round once. A shortened series (degree 7) failed both the oracle and the cross-host pin, so the series' length is not a tuning knob.
