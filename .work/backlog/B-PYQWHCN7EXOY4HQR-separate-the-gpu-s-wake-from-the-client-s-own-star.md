---
created: 2026-12-04
---

# B-PYQWHCN7EXOY4HQR Bring launch to first frame under 3 s from a cold GPU

## Why
Launch to first frame is 4.27 s on rob1 against 3 s, about 4.2 s of it the Radeon waking (L-QJRSJPSAI3AV32QW). The owner counts the wake, since a player launching the game meets a cold GPU (D-CBCY4M2MH23FPM7A).

## Notes
perf. Mark the context's creation apart from the client's own start, then start the GPU's wake at launch, in parallel with the rest of startup, and measure what is left.
- identity and fit read 4.29 s and 4.3-5.2 s on rob1, mostly the cold wake.
