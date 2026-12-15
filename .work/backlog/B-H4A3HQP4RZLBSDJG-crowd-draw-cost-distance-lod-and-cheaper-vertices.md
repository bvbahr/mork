---
created: 2026-12-04
---

# B-H4A3HQP4RZLBSDJG Crowd draw cost: distance LOD and cheaper vertices

## Why
The framed single-kind crowd at 300 spawns (301 drawn) on the reference Radeon VERDE exceeded 4 ms by 0.571 ms: actors 4.374 plus upload 0.197 ms, both p99 upper bounds (U-25AUAKLX5ZM3LGZ3, 7594480851). This exploratory horde load is not a miss at the working 128 (D-NDLPFZEBKPAENHEZ).

Historical comparison only, different renderer provenance and geometry: on the reference machine the crowd of 300 humanoids takes 5.6 ms of GPU time, triangle-bound: 733k triangles for about 50k fragments. Beside terrain's 7 ms share that is over 12 ms, too much for a 60 Hz budget on the reference, and 1.6 ms over the actors' 4 ms (D-CBCY4M2MH23FPM7A).

## Notes
perf. Candidates, biggest first: distance LOD (2–4x fewer triangles), per-actor frustum culling, packed 12–16 byte vertices, yaw baked into bone matrices, two texels per bone. Measure each on the reference machine (D-BRIC4XEFD4VCJ7SO).
- Overarching review 4 (F8), 2026-12-08: the crowd baseline has moved. The crowd (then client/src/crowd.c, now the core's `capi/src/crowd.rs`, D-SMS3YQGY5HXLLELU) picks kinds uniformly, so a third of the 300 is now the player doll at 14,914 triangles against the bogling's 2,060 and the gorehorn's 2,814: about 1.98M triangles, some 2.7 times the 733k of the 5.6 ms baseline. task/doll-mesh's run on the reference machine read gpu-actors p50 about 23 ms; it is a new stress baseline, not a regression against the old one (since re-measured mobs-only on trial-actors, D-NDLPFZEBKPAENHEZ).
