---
created: 2026-12-04
---

# B-XEFJO63PLFZXO4AF Perf: measure a UI script that works every frame, then cut what it allocates

## Why
Performance work. The 3 ms criterion was measured on a screen whose script runs only when the view changes, so the script thread's cost under steady work is unmeasured. The UI spike's inventory screen cost 0.96/1.19 ms p50/p99 a frame on rob1 under Janet, most of it the script's own ui call, with its allocations feeding the GC; the Luau probe read 0.608/1.09 ms. The script runs on its own thread (D-XWZZ4ZLC54CTEBWR), so this is the UI thread's cost a frame, not main-thread time; no record sets a target.

## Notes
- The rob1 `ui-screen` run counted 2 script frames over 607. A screen with animated content would run the script every frame.
- Merged from B-VCXUJSR73UYBZJ4Y: then profile that screen's ui call, reuse unchanged subtrees across frames, and keep per-frame garbage small.
