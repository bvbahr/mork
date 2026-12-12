---
date: 2026-12-12
read_if:
  - running mise run check and mise run test at once
  - a duplicate definition in mork_core.h
refs:
  - scripts/build.sh
---

# L-BZNCOJTZ6AWDXIY5 check and test in one checkout race on the generated core header

## Observation
Running `mise run check` and `mise run test` at once in one checkout failed the client build with duplicate definitions in the generated core header.

## Why it matters
Both regenerate the header into the same checkout's build folder, so one reads it while the other rewrites it. That is a failure of the run, not of the code: run them one after another in a checkout, or in separate worktrees.
