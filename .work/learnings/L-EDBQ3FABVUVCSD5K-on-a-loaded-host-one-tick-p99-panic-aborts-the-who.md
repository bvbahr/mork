---
date: 2026-12-05
read_if:
  - a world test flakes locally
  - you loop a test binary to judge a flake
refs:
  - server/tests/world.rs
  - scripts/world.sh
---

# L-EDBQ3FABVUVCSD5K On a loaded host one tick-p99 panic aborts a directly run world binary, so its loop proves nothing about other tests

## Observation
At a load average of 30 to 50 on the dev host, the edit-agreement tests panicked on a tick p99 of 9 to 79 ms, which aborts the whole world binary before later tests run. On rob1 at load 0.2 all of it passes with a tick p99 near 0.4 ms.

## Why it matters
A loop of the whole binary on a loaded host is no evidence about any one test. Judge timing flakes on the reference machine, or run the test in question alone by filter. The suite runs each test in its own process (D-LBWFFPODJ6TRMWGB), so there one panic costs one test; this holds for a direct run of the binary, as scripts/world.sh does.
