---
created: 2026-12-04
---

# B-PS2BSVIDQ6PLNUQV Cut the Luau host's guard, tree-build and heap costs

## Why
perf. The probe's guards cost time the bench does not isolate: the always-on interrupt callback is +13-23% over none on a loop-and-call micro-bench (measured on a loaded host, not rob1), and the interrupt-polling sort wrapper makes sorting 1M numbers about 6x slower. Luau's C-side tree build is about twice Janet's (0.15 against 0.08 ms p50 on rob1) and its heap about 1.7x (0.55 against 0.32 MiB). All fit the 8 ms main-thread budget (D-CBCY4M2MH23FPM7A) today. Luau is the host (D-XWZZ4ZLC54CTEBWR).

## Notes
Measure the callback on the reference machine with an A/B. Poll every k comparisons in a C sort instead of a call per comparison. Profile the tree build's table walks.
