---
status: accepted
date: 2026-12-04
read_if:
  - you measure frames or GPU time, or set a GPU budget
  - you run anything that draws on rob1
refs:
  - scripts/deploy.sh
---

# D-MGVB3Y5TZOICNH6Y rob1's Radeon was the reference GPU

## Context
rob1 was the reference machine from 2026-12-04 to 2026-12-09, for its Radeon, and is again from 2026-12-10 (D-RU5OXNOXJ2EKDEIZ). rob1 also has an Intel HD 530, which drives its display, and a run takes the Radeon only when told to (L-DVZIEHVJRWR6FUZY).

## Decision
The Radeon was the reference GPU, by the owner (2026-12-04), and a number from rob1's iGPU is no reference number. The Radeon is the baseline for historical rob1 GPU measurements, not the target of current deploys.

## Why
The 13-year-old iGPU is too slow to be a target players have; the Radeon is the weak-but-real GPU the budgets are for.

## Consequences
The owner confirmed the Radeon as the GPU the budgets are for (2026-12-10, D-CBCY4M2MH23FPM7A). The spikes' rob1 numbers took the first hardware GPU their EGL device list offered and are re-measured on the Radeon before budgets rest on them.
