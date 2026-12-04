---
created: 2026-12-04
---

# B-RFY5V7LOMCFXGAT7 Tighten the instruments' tests: realloc in one step, a tested growth rule, a two-sided GPU count

## Why
TODO: the need or problem, and who has it.

## Notes
From the instruments verification review. The counting allocator's realloc subtracts then adds, so a reader can see a false dip that hides a small leak: one fetch_add of the difference. Pull the three-span growth rule into a function and test it catches a rising series. Histogram gets its own in-place init in core instead of capi asserting its zero layout (and Pool::new is still built on the stack). frame.sh should check timed plus untimed equals frames minus one.
