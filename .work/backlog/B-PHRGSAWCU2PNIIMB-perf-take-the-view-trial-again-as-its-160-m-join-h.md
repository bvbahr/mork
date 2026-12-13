---
created: 2026-12-11
---

# B-PHRGSAWCU2PNIIMB perf: take the view trial again, as its 160 m join has moved

## Why
perf (task/queue-counters). The view trial's 160 m join on the reference machine is now 4.78 to 5.28 s (mean 5.03 s, n=12, main at de308a6e) against the 5 s join budget (D-CBCY4M2MH23FPM7A), down from 5.64 s on 2026-12-09, and 160 m no longer refuses. The view's limit, found at 128 m, may have moved.

## Notes
Take the whole view trial again on the reference machine when revisiting the view-distance limit (`slice/limits` is closed); the queue-counters figures are in task/queue-counters' Evidence (dig U-XGKCYOYXWOQJPJSP).
