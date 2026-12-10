---
created: 2026-12-04
---

# B-RETNLXFQNLMZ63M3 The horde's actor budget has its instrument again: the crowd framed, measured, and gated

## Why
The horde's actor budget (4 ms, D-CBCY4M2MH23FPM7A) was measured with the crowd framed; the framed crowd has not been measured since, so a crowd regression can hide. The 5.6 ms for 300 actors on rob1 ran headless on the first hardware EGL device, which may have been the iGPU; the budget rests on rob1's Radeon (owner, 2026-12-10, D-CBCY4M2MH23FPM7A), so it is re-measured there. And the actors' share is two figures nobody adds up or gates, so an actor regression or a throttled run can pass a measured run unnoticed. Horde is who judges against it.

## Notes
perf. `trial-actors` supplies the crowd's viewpoint, kind and default count; keep `crowd.sh [actors]` to select a rung. Remaining: measure the framed crowd, record the renderer, and judge the combined `gpu-actors` and `gpu-upload` share under the trial's budget rule. The budget stands as confirmed; a change to it is a proposal to D-CBCY4M2MH23FPM7A. Merged from B-3VPJ2PY2MRFETFOF and B-4S7BPIT7YQGKGRBW.
- Overarching review 4 (F8): the crowd run names its kinds (mobs only for the horde baseline), so a player-model change cannot move the horde's instrument.
- Overarching review 5: ci-shots gave world.actor_kind, one kind or all (core/src/content/client.rs#ClientWorldContent). The horde baseline needs a set of kinds, or a crowd content set per mob kind; slice/limits made that the `trial-actors` content set, its count a run argument (declined as content: it drives the client's own measuring load).
- Then run the framed crowd through deploy and record the renderer; a change to the actor budget is a proposal to D-CBCY4M2MH23FPM7A, not a rebase. Terrain's number is already answered on the Radeon (L-GD2FKL5WRNUN7H5R and slice 7's runs).
- The actors' 4 ms GPU share is gpu-actors plus gpu-upload: scripts/frames.sh sums and gates them; the CPU Draw scope's description names the upload's copy (capi/src/timings.rs); the unsynced check's 0.8 and 0.9 refresh margins leave about 0.7 ms at 144 Hz, which present overhead could eat.
