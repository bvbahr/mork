---
date: 2026-12-12
read_if:
  - optimising flashlight beam traversal or estimating the cost of remote occlusion
refs:
  - client/src/beams.h#beam_clear
---

# L-PHS43FAQOWGSQ7D2 Shorter beams and larger blocks did not make the own walk cheaper

## Observation
On the reference machine a simple voxel walk across much of the night view added 3.3–3.6 ms to terrain p99 for one beam, about 4 ms apiece for seven overlapping. With real boxes and a bit per four-voxel block, the own walk still cost 2.2–2.4 ms against about 0.7 ms for the light alone. Neither eight-voxel blocks nor a 12 m range showed a saving.

## Why it matters
Neither range nor the number of blocks predicts the saving. Even removing every remote wall test, an incorrect picture, held the ordinary terrain limit on four of four visits in one round but only one of four in another. That leaves no demonstrated allowance for an exact substitute and its fallback.
