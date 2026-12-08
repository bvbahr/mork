---
created: 2026-12-04
---

# B-VCXUJSR73UYBZJ4Y UI scripts: cut what a screen allocates per frame

## Why
perf. The UI spike's inventory screen cost 0.96/1.19 ms p50/p99 a frame on rob1 under Janet, most of it the script's own ui call, with its allocations feeding the GC; the Luau probe read 0.608/1.09 ms. The script runs on its own thread (D-XWZZ4ZLC54CTEBWR), so this is the UI thread's cost a frame, not main-thread time; no record sets a target.

## Notes
Profile the ui call, reuse unchanged subtrees across frames, keep per-frame garbage small.
