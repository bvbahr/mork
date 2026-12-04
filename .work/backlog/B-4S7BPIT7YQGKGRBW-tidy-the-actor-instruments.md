---
created: 2026-12-04
---

# B-4S7BPIT7YQGKGRBW Tidy the actor instruments

## Why
TODO: the need or problem, and who has it.

## Notes
The actors' 4 ms GPU share is gpu-actors plus gpu-upload, and nothing sums or gates them (scripts/frames.sh); the CPU Draw scope's description omits the upload's copy (capi/src/timings.rs); the unsynced check's 0.8 and 0.9 refresh margins leave about 0.7 ms at 144 Hz, which present overhead could eat.
