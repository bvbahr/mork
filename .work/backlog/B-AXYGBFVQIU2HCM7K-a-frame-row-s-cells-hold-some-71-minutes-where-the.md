---
created: 2026-12-11
---

# B-AXYGBFVQIU2HCM7K A frame row's cells hold some 71 minutes where the histogram keeps far more

## Why
A frame row's cell holds some 71 minutes (u32 microseconds) where the histogram keeps 2^40 us, so a frame across a suspend reads less in its row than in the summary. Widening the micros cells costs 4 bytes a timing, 88 on today's 224-byte row, some two fifths more, for a frame no stutter is; the rows stay u32 until a reader needs it.

## Notes
- slice/perf-hud (U-GEEC7FCEUHFLLWEH); `capi/src/timings.rs#FrameRow`.
