---
date: 2026-12-12
read_if:
  - comparing frame-beams GPU timings or checking coarse beam coverage
refs:
  - client/src/beam_exposure.c#beam_exposure_report
  - client/src/beams.h#beam_at
---

# L-6QFB4PLKSGGFDO3W Listed beams and coarse fragments do not count walks

## Observation
Eight seats did not guarantee even one draw with eight beams listed, let alone overlap. The shader has 31 slots. Moving the coarse boundary to 8 m increased coarse fragments but yielded no coarse walks in either count run. Even the sign of the own-beam mean difference between two-sided and front-only shaders changed between rounds, including a scene where range rejected the back walk entirely.

## Why it matters
A published box need not be listed, and a listed beam can miss the fragment. Replaying one GPU frame holds poses and streaming fixed for a comparison; separate visits do not. For ordinary timings, exposure across draws and in both terrain and whole-GPU tails matters within the same interleaved round. A cost per listed beam is neither a marginal cost nor proof that either side ran a walk.
