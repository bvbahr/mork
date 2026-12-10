---
date: 2026-12-10
read_if:
  - you optimise carried lights' GPU cost
refs:
  - core/src/replica/lights.rs#merged_groups
---

# L-QT67UVKE6JXLTGUE A carried light's grid that covers the view costs terrain about 2 ms p99 however many lights it holds

## Observation
Merging seven glowsticks into two grids took terrain from 9.3 to 10.1 ms to 6.3 to 7.8 on the reference machine.

## Why it matters
A grid's cost is its coverage of the screen: fewer grids, not fewer lights in them, is what the GPU feels.
