---
date: 2026-12-10
read_if:
  - you make the suite or CI faster, or write a test that reads or edits server state in a loop
refs:
  - server/src/desk.rs#Desk::call
  - .github/workflows/ci.yml
---

# L-UFLJ4CIJEFEELKTO CI's Rust step is bound by total test time, and every server read from a test costs a tick

## Observation
CI's Rust step runs tests on the runner's few cores, so its time is the sum of test times shared over them, not the longest test: cutting one test's seconds saves only a fraction of them on the step, while a serial step's seconds are saved whole. Each read or edit a test makes of server state waits for the sim's next tick (Desk::call), so reads in a loop are a hidden cost.

## Why it matters
To make CI cheaper, cut serial steps first and many tests' tick waits second (read together, lay faster); one slow test matters less than it looks.
