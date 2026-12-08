---
created: 2026-12-04
---

# B-4S7BPIT7YQGKGRBW Tidy the actor instruments

## Why
The actors' 4 ms GPU share (D-CBCY4M2MH23FPM7A) is two figures nobody adds up or gates, and the unsynced check's margins are thin at high refresh rates, so an actor regression or a throttled run can pass a measured run unnoticed. Horde is who judges against it.

## Notes
The actors' 4 ms GPU share is gpu-actors plus gpu-upload, and nothing sums or gates them (scripts/frames.sh); the CPU Draw scope's description omits the upload's copy (capi/src/timings.rs); the unsynced check's 0.8 and 0.9 refresh margins leave about 0.7 ms at 144 Hz, which present overhead could eat.
