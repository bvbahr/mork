---
date: 2026-12-09
read_if:
  - you write a test that begins or ends stamps
refs:
  - tools/harness/src/machine.rs#BUSIEST_SAMPLE
---

# L-TSIMH6QKPPX4B5AW A stamp's load sample costs a little over half a second, so stamp tests read a stand-in for top

## Observation
stamp.sh's load runs top over half a second of frames, a little over half a second a stamp begin or end (about 0.6 s each in stamp-test, locally and on CI).

## Why it matters
A test of what a stamp end does reads a stand-in for top and keeps the machine's own load to the one real stamp it needs; seven ends on the real top cost CI's counted suite about 7 s (task/ci-headroom).
