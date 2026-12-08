---
created: 2026-12-04
---

# B-RETNLXFQNLMZ63M3 The horde's actor budget has its instrument again: the crowd framed, measured on the Radeon, and gated

## Why
The horde's actor budget (4 ms, D-CBCY4M2MH23FPM7A) was measured with the crowd framed; crowd.sh now flies the terrain viewpoints, so its actor figure no longer compares with that baseline and a crowd regression can hide. The 5.6 ms for 300 actors on rob1 ran headless on the first hardware EGL device, which may have been the iGPU, while the budget must rest on a Radeon number (D-MGVB3Y5TZOICNH6Y, D-BRIC4XEFD4VCJ7SO). And the actors' share is two figures nobody adds up or gates, so an actor regression or a throttled run can pass a measured run unnoticed. Horde is who judges against it.

## Notes
perf. crowd.sh now flies the terrain viewpoints, so its gpu-actors figure no longer frames the 300 actors the horde budget was measured on. An orbit viewpoint in a content variant would restore the comparison. Merged from B-3VPJ2PY2MRFETFOF and B-4S7BPIT7YQGKGRBW.
- Overarching review 4 (F8): the crowd run names its kinds (mobs only for the horde baseline), so a player-model change cannot move the horde's instrument.
- Overarching review 5: ci-shots gave world.actor_kind, one kind or all (core/src/content/client.rs#ClientWorldContent). The horde baseline needs a set of kinds, or a crowd content set per mob kind; with the orbit viewpoint that makes the crowd run a content set like doll-close, count included, and scripts/crowd.sh's --actors and its 'the horde the actor budget is set for' comment go.
- Then run that crowd through deploy with the Radeon selected, stamped, and correct the records that quote 5.6 ms (D-CBCY4M2MH23FPM7A, B-H4A3HQP4RZLBSDJG) if it moves. Terrain's number is already answered on the Radeon (L-GD2FKL5WRNUN7H5R and slice 7's runs).
- The actors' 4 ms GPU share is gpu-actors plus gpu-upload: scripts/frames.sh sums and gates them; the CPU Draw scope's description names the upload's copy (capi/src/timings.rs); the unsynced check's 0.8 and 0.9 refresh margins leave about 0.7 ms at 144 Hz, which present overhead could eat.
