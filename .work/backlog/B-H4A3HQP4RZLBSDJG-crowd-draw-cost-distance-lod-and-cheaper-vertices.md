---
created: 2026-12-04
---

# B-H4A3HQP4RZLBSDJG Crowd draw cost: distance LOD and cheaper vertices

## Why
On rob1 the crowd of 300 humanoids takes 5.6 ms of GPU time, triangle-bound: 733k triangles for about 50k fragments. Beside terrain's 7 ms share that is over 12 ms, too much for a 60 Hz budget on the reference, and 1.6 ms over the actors' 4 ms (D-CBCY4M2MH23FPM7A).

## Notes
perf. Candidates, biggest first: distance LOD (2–4x fewer triangles), per-actor frustum culling, packed 12–16 byte vertices, yaw baked into bone matrices, two texels per bone. Measure each on rob1 (D-BRIC4XEFD4VCJ7SO).
