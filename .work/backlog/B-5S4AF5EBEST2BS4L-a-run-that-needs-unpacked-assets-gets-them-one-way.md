---
created: 2026-12-09
priority: '2'
---

# B-5S4AF5EBEST2BS4L A run that needs unpacked assets gets them one way, not by running the whole suite

## Why
A deploy from a checkout whose build folder is new (removed by hand on 2026-12-09, or by B-DFUUNZESXUD6OKLB's pruning) stops in bundle.sh with "no unpacked assets; mise run test unpacks them". On the build host the full suite is not run locally, so the fix the message names is the wrong one: the deploy-lock coder ran the suite's unpack step alone (mork-assets unpack) under rob1.lock, then deployed.

## Notes
- The refusal is written four times in three wordings: scripts/bundle.sh:39, scripts/fixtures.sh:56, scripts/ui-screen.sh:18 and scripts/frames.sh:105. One way per thing: one helper (env.sh) that unpacks the pinned packs when they are missing, or one refusal naming one unpack command (a mise task), used by all four.
- A build that a deploy depends on makes its own inputs: deploy's build could unpack as it builds.
