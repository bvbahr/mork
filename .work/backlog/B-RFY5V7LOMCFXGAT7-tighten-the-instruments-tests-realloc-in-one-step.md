---
created: 2026-12-04
---

# B-RFY5V7LOMCFXGAT7 Tighten the instruments' tests: Histogram's own init, a two-sided GPU count

## Why
Every budget is judged by these instruments (D-CBCY4M2MH23FPM7A): an unbalanced GPU count can pass a bad run, and a layout that capi asserts instead of the core setting it up can drift unseen.

## Notes
From the instruments verification review. Histogram gets its own in-place init in core instead of capi asserting its zero layout (and Pool::new is still built on the stack). the frame judge (`harness run frame`) should check timed plus untimed equals frames minus one.
- The counting allocator's realloc and the three-span growth rule moved to B-HFQL4VYHNZAJF3MU, with the rest of the allocation test's rework.
