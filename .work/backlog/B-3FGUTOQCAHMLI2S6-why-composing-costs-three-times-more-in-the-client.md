---
created: 2026-12-04
---

# B-3FGUTOQCAHMLI2S6 Why composing costs three times more in the client than in the bench

## Why
On rob1, composing 300 actors takes 0.73 ms p50 in the bench but 2.4 ms in the client's pump, on the same CPU. Something in the client (cache pressure, the GPU driver's thread, the timing scope) triples the cost.

## Notes
perf. Profile the client's pump on the reference machine before optimising the composer itself; then consider composing across workers and reduced-rate posing for distant actors.
- The client's figure is wall time (capi/src/timings.rs); re-read it on thread CPU (B-3NCM2M2I7ER7NRNT) before looking for a cause in the code.
