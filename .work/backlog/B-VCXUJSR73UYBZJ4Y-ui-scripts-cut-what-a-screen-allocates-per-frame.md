---
created: 2026-12-04
---

# B-VCXUJSR73UYBZJ4Y UI scripts: cut what a screen allocates per frame

## Why
perf. The inventory's script frame on rob1 is 0.96/1.19 ms p50/p99 against a 1 ms target; most of it is the script's own ui call (0.60/0.77 ms), and its allocations feed the GC (0.21/0.30 ms).

## Notes
Take it in whichever host the Luau probe settles on: profile the ui call, reuse unchanged subtrees across frames, keep per-frame garbage small.
