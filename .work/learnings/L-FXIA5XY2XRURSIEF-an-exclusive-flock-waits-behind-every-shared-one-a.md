---
date: 2026-12-09
read_if:
  - you take a lock exclusively that builds take shared
refs:
  - tools/harness/src/lock.rs#take
---

# L-FXIA5XY2XRURSIEF An exclusive flock waits behind every shared one asked for after it

## Observation
Linux flock gives a waiting exclusive request no preference: shared holds asked for after it are granted past it.

## Why it matters
A steady stream of `flock -s` builds can keep a measured run from its lock indefinitely. The old caller's `flock -x` had that exposure unbounded; the harness's lock wait (lock.rs `take`) bounds it by what is left of the quiet wait, and a run past it is void (D-4DCUEZRCVRYPM5K4).
