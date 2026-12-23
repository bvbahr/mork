---
date: 2026-12-23
read_if:
  - you make a buffer or an image for a session
  - a client must fail cleanly when the GPU has no memory left
refs:
  - client/src/gpu_errors.h
---

# L-S2QK6EBZ2APOLIPQ Under sokol's GL a resource's VALID state says nothing of whether the driver gave it storage

## Observation
sokol marks a buffer or an image VALID once its GL calls are made, and does not ask whether the driver refused the storage. The refusal is only in GL's own error flag. Whoever allocates for a session clears that flag before and reads it after.

## Why it matters
A check of the state alone accepts a session whose arrays have no memory behind them, which then draws nothing or fails far from the cause.
