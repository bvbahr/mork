---
status: proposed
date: 2026-12-12
read_if:
  - considering a tolerance for isolated actors-pump spikes
refs:
  - tools/harness/trials.json
  - tools/harness/src/trial/walk.rs#CONFIRMS
---

# D-JVNQJB5E4K65TZ52 Count frames over 3 ms at 192 and 256 actors instead of judging the maximum

## Context
At 192 and 256 actors, one expensive frame can fail a run whose p99 holds. A maximum alone cannot distinguish one such frame from many.

## Decision
Proposal only: judge the actors' frame at these rungs by a bound on frames over 3 ms rather than failing on the first. The owner chose investigation first, not a tolerance.

## Why
A count could distinguish isolated spikes from recurring hitches that a percentile hides. It would also admit hitches the present rule excludes. Eight breaches in 40,000 isolated pumps at 256 are not a calibrated frame allowance.

## Consequences
No change unless the owner defines the systems, allowance or rate, window and repeated-run rule before measurement and approves amending D-CBCY4M2MH23FPM7A. Adoption would require matching trial design, budget data and judgement. Until then the single worst frame counts and 128 remains a reference.
