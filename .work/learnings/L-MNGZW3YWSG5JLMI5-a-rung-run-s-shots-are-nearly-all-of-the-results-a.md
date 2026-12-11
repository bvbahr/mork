---
date: 2026-12-11
read_if:
  - shrinking the results archive
  - changing how a rung run saves its shots
refs:
  - scripts/trial.sh
---

# L-MNGZW3YWSG5JLMI5 A rung run's shots are nearly all of the results archive

## Observation
A rung run's shots are stored almost uncompressed: a 1280x720 PNG is 2.77 MB, 0.29 MB gzipped on average, so they are the results archive's whole mass and gzip shrinks it about tenfold (task/bundle-cost, a view trial's archive).

## Why it matters
A smaller archive starts at the PNG writer's compression, not at the archive.
