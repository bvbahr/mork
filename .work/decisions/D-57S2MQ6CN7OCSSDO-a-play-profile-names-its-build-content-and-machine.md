---
status: accepted
date: 2026-12-11
read_if:
  - you judge or compare figures from a player's machine
  - you change what a profile names
refs:
  - capi/src/profile.rs#Maker
  - tools/harness/src/profile.rs#show
---

# D-57S2MQ6CN7OCSSDO A play profile names its build, content and machine but is no stamp and is judged against no budget

## Context
A profile is taken on the owner's own machine while they play (slice/perf-hud, U-GEEC7FCEUHFLLWEH). A measured run's figures are judged against budgets on the reference machine under a stamp (D-CBCY4M2MH23FPM7A, PILLARS.md, One reference machine).

## Decision
A play profile names what made it: the build (D-SD7M4DRPYS7VCG7N), both content identities, the host, its CPU and threads, the GPU that drew and its trail. It is no stamp, the harness's reader says it is a play profile and no measurement, and nothing judges it against a budget; the debug text draws no budget beside a figure either.

## Why
The names let the lead tell which commit, content and machine a stutter came from. A play session cannot answer for the machine's load, governor or power, which a stamp must (D-RD4M4XKIL3AKTVZI), so a figure set against a budget there would look like a verdict it is not.

## Consequences
A profile is a data point that points at a measured run to take, never evidence that a budget holds or fails.
