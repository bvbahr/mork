---
date: 2026-12-09
read_if:
  - you write a test that begins or ends stamps
refs:
  - tools/harness/src/machine.rs#BUSIEST_SAMPLE
---

# L-TSIMH6QKPPX4B5AW A stamp's load sample costs half a second, so tests of a stamp take none of it

## Observation
A stamp's load (tools/harness/src/machine.rs `load`) samples the busiest processes from /proc over `BUSIEST_SAMPLE`, half a second, which every real stamp begin and end pays.

## Why it matters
A test of what a stamp begin or end does must not pay it per case: the crate's unit tests run with `BUSIEST_SAMPLE` at 0 s, as they read no stamp's busiest, and measure-test.sh ends no real stamp. On the shell stamp, seven ends on the real top cost CI's counted suite about 7 s (task/ci-headroom).
