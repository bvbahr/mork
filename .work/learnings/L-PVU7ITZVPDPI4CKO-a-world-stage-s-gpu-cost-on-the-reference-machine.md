---
date: 2026-12-11
read_if:
  - you change a world fragment stage's arithmetic
  - a shader change that computes the same costs GPU time on the reference machine
refs:
  - client/src/light_check.h#lit_surface
---

# L-PVU7ITZVPDPI4CKO A world stage's GPU cost on the reference machine moves with how its product is grouped

## Observation
In task/check the terrain fragment stage's light product grouped as `albedo * (bright * (open * face))` cost 0.13 ms of terrain GPU time on the reference machine, at p99 and in the mean, over `albedo * (bright * open * face)`, the same picture. A bisection of two rounds a build pinned it to the grouping alone: the stage's text otherwise unchanged cost nothing, and an extra power when the check is off did not cause it.

## Why it matters
A world stage's cost on the reference machine moves with how its arithmetic is written, not only with how much of it there is. A change to a world stage, even one that computes the same values, is measured there before it is called free, and a cost found there is bisected down to the expression rather than put down to the operation count.
