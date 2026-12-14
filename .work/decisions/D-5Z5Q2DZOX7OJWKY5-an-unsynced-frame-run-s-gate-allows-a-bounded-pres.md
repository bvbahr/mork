---
status: accepted
date: 2026-12-10
read_if:
  - you change the frame judge's unsynced gates or their presenting allowance
  - you judge a throughput frame run whose work is light
refs:
  - tools/harness/src/frames.rs#unsynced_gates
  - tools/harness/src/frames.rs#PRESENT_ALLOWANCE_US
  - tools/harness/src/frames.rs#unsynced_gates_allow_presenting_cost_and_catch_limiters_and_vsync
---

# D-5Z5Q2DZOX7OJWKY5 An unsynced frame run's gate allows a bounded presenting cost measured on the reference machine

## Context
An unsynced frame run is judged by its frame interval against the work in a frame (D-NBONQOCRU2UWE2FN's throughput run), which catches a throttle. Presenting a frame costs time that neither the GPU's timer nor the main thread's CPU counts, and light work leaves that cost larger than the gate's share of the work: the view trial's 32 m rung failed on the reference machine's integrated GPU though it held every budget. The owner chose a bounded allowance measured on the reference machine (2026-12-10, review 24's sheet, light-frame-gate = measured-allowance). Measured on its Radeon at 7b14682f (frame-unsynced on the view trial's 32 m set twice and its 48 m set once), the cost was about 1.1 ms a frame, the same at both view distances.

## Decision
An unsynced run's frames pass when they come within the gate's tenths of their work plus a fixed presenting allowance in microseconds, a number set from the reference machine's measured presenting cost with margin, nearly twice it, and kept where the gate is.

## Why
A cost that stays the same per frame as the work grows is added, not multiplied: a ratio alone fails light work for presenting it, and widening the ratio instead would let a throttle hide behind heavy work. A bounded allowance keeps the gate a throttle detector: a frame limiter at 120 fps on a 60 Hz screen, which beats the refresh and so passes that gate, still comes in far behind light work and its allowance. The margin is for runs of the same machine; another machine's presenting cost is a new measurement, not a reason to raise the number by drift.

## Consequences
A limiter whose cap is faster than the work's share plus the allowance passes unseen: a 120 fps cap is caught, a much faster one need not be. The frame judge's tests prove both sides on the measured shapes.
