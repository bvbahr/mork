---
created: 2026-12-12
---

# B-4SWJ5N2RWJ2GKI2X Lay the walk scenarios' floor and wall together with a laying level in support

## Why
The scenarios' walk tests lay floor and wall with `support::level`, which fills at the single desk, one request per tick. A `level` that lays together, as `support::lay` does, would cut about 1 s a test.

## Notes
From task/suite-headroom's harvest (U-IXPNAXXWYP56L62F). Held back by task/beam-probes (U-5DSCAMANDQYKV3QI), which edits support/mod.rs; do it once that merges.
