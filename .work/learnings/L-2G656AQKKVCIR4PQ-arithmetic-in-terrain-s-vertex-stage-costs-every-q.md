---
date: 2026-12-22
read_if:
  - you add to terrain's vertex stage, or a quad form that few quads take
  - terrain's GPU time rose with the same quads drawn
refs:
  - client/src/terrain.c
---

# L-2G656AQKKVCIR4PQ Arithmetic in terrain's vertex stage costs every quad on the reference machine, a branch it does not take included

## Observation
The sloped forms of the terrain quad raised terrain's mean GPU time from 3.62 to 3.80 ms in a scene without a slope (task/ramp-draw; runs of the `frame` scenario, about 1210 frames each; two runs of one build differ by up to 0.03 ms). Taken apart by variants: the slope's arithmetic in the vertex stage was nearly all of it, and the fragment stage's derivatives, first suspected, 0.02 ms. Gathering the slope's part in one branch gave back about 0.1 ms, yet that branch still cost about 0.1 ms where no quad took it. Turning the corner to its axis by selects between swizzles, in place of indexing a vector with a variable, gave back 0.07 ms more, which put terrain at 3.59 ms, under what it cost before slopes.

## Why it matters
A form few quads use is paid for by all of them, so it is measured in a scene that holds none. The ordinary path is where time is won back: an index that varies is dear there, and the suspected line is worth a variant before it is rewritten.
