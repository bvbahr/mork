---
date: 2026-12-10
read_if:
  - you make the suite or CI faster, or write a test that reads or edits server state in a loop
refs:
  - server/src/desk.rs#Desk::call
  - .github/workflows/ci.yml
  - .config/nextest.toml
---

# L-UFLJ4CIJEFEELKTO The Rust step is bound by total test time only while a test fills a core, and every server read from a test costs a tick

## Observation
With one test per core, the Rust step's time is the sum of test times shared over the cores, not the longest test: cutting one test's seconds saves only a fraction of them on the step, while a serial step's seconds are saved whole. That held until the suite profile ran six tests at once on the measuring host's four cores (`.config/nextest.toml`): most server tests wait on ticks, sockets and timers, so their waits overlap, and the step is then bounded by its longest tests, crowd and viewer serialized (shown on the build host pinned to four cores, where the wall stopped falling past six threads; the measuring host's counted run confirmed the wall gain only, 57 s against 68 s before). Each read or edit a test makes of server state waits for the sim's next tick (Desk::call), so reads in a loop are a hidden cost.

## Why it matters
To make CI cheaper, cut serial steps first and many tests' tick waits second (read together, lay faster). Under overlapping waits the longest tests set the step, so shortening or splitting them is what moves it, and the summed test-seconds a run prints rise while the wall falls and judge nothing.
