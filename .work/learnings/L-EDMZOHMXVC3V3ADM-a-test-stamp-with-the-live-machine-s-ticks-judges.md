---
date: 2026-12-09
read_if:
  - you write a test that judges a stamp or a measured run
refs:
  - tools/harness/src/verdict.rs
  - scripts/measure-test.sh
  - tools/harness/tests/supervise.rs
---

# L-EDMZOHMXVC3V3ADM A test stamp with the live machine's ticks judges the test host's load

## Observation
The shell stamp tests' frame cases, before tools/harness took them over, ran a stamp with the live machine's ticks against a 100 % limit and went void when rob1's other processes reached 104 %.

## Why it matters
A test stamp with live ticks judges the test host's load, not the case; judged cases use stamps with fixed ticks (judged_stamp), so a loaded build host cannot flip them. A test that runs the whole harness reads the load from `/proc/stat`, which cannot be stood in, and the share can pass 100 %: the measured frame runs' integration tests (`tests/supervise.rs`) were seen void once in eight at a 100 % limit, so they set `TEST_OTHERS_PERCENT` far above any share.
