---
created: 2026-12-12
---

# B-6XL5CUYU7MH5HUCY Allow extra boundary runs and settle the confirmation rule beyond three runs

## Why
The owner wanted more 160 m runs, then five runs per actors rung. Both needed single deploys and hand judgement. At three runs, two upper breaks and a strict majority agree; at five they differ.

## Notes
Allow extra runs at a chosen boundary through the driver (tools/harness/src/trial/walk.rs, CONFIRMS). Settle the rule with the owner before changing it: the lower must always hold; the owner's five-run round required at least two upper breaks, while State::Settled requires a majority (three of five). Document and test mixed results for both counts, including reused runs. Original Confirm: U-X5SCOV2KF2G6VDXU, DESIGN, Walking the rungs.
