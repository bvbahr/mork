---
date: 2026-12-10
read_if:
  - you judge an unsynced frame run's interval against its work
  - you read frame rates far above the refresh
refs:
  - tools/harness/src/frames.rs#unsynced_gates
---

# L-OZNIB5CZTFPYQMXY Presenting a frame costs a fixed time per frame that neither the GPU timer nor the main thread's CPU counts

## Observation
On the reference machine, presenting adds about 1.1 ms a frame on its Radeon through DRI_PRIME (1,056 to 1,088 us, the same at 32 m and 48 m of view) and about 310 us on its HD 530. At high frame rates the frame interval is then not a multiple of the work in it, which is why the unsynced gate carries a fixed allowance beside its ratio (D-5Z5Q2DZOX7OJWKY5).

## Why it matters
Light work on a fast GPU looks throttled by a ratio alone; a fixed allowance tells presenting from a frame limiter, as long as the limiter's cap is well above the allowance.
