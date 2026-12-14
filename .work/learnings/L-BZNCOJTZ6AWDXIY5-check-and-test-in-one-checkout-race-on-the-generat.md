---
date: 2026-12-12
read_if:
  - running mise run check, mise run analysis and mise run test at once
  - a duplicate definition or missing mork_core.h
refs:
  - scripts/build.sh
  - scripts/header.sh
  - scripts/analysis.sh
---

# L-BZNCOJTZ6AWDXIY5 check, analysis and test in one checkout race on the generated core header

## Observation
Running `mise run check`, `mise run analysis` or `mise run test` concurrently in one checkout fails the client build or C lint with duplicate definitions or a missing generated core header.

## Why it matters
All three invoke `scripts/header.sh`, which removes and regenerates `mork_core.h` into the same checkout's build folder, so one reads it while another rewrites it. That is a failure of the run, not of the code: run them one after another in a checkout, or in separate worktrees.
