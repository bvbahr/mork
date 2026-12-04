---
date: 2026-12-04
read_if:
  - you change how many completions the core takes per pump
  - a client test waits for a view to load under a software renderer
refs:
  - core/src/replica.rs
---

# L-EOVEURXNV3KQTXUJ The core's completions per pump tie chunk intake to the frame rate

## Observation
The core takes 64 completions per pump, so a full 9-chunk load takes about 220 frames: about 4 s on rob1, but past a 30 s timeout under llvmpipe at 6 fps.

## Why it matters
Load time scales with frame time, so a slow frame slows the stream too; tests under a software renderer need a small view, and a heavier frame lengthens joining.
