---
date: 2026-12-09
read_if:
  - you write a check of what a script needs or ships
refs:
  - scripts/bundle.sh
---

# L-WUH27DMKJD4YXURQ What a shell script needs cannot be read from its text

## Observation
A check that read each bundled run's needs from its shell script text followed the repo's conventions (sourced scripts, env.sh's *_binary helpers, content_dir <literal>) and still missed content sets passed as arguments (frames_run crowd trial-actors, since moved into the harness's run table), the unpacked assets and measure.env, while its own test passed.

## Why it matters
What a shell script needs cannot be read reliably from its text. Prove a run by running it.
