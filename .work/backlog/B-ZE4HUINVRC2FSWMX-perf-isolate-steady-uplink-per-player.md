---
created: 2026-12-12
---

# B-ZE4HUINVRC2FSWMX Perf: isolate steady uplink per player

## Why
The 64 kbit/s uplink budget is per player in steady play. The server received 1,222,780 B over 20.007 s in U-25AUAKLX5ZM3LGZ3, but that includes joining. The resulting 489 kbit/s cannot judge the budget.

## Notes
Perf: measure per-player receive deltas over the same settled world phases as downlink (B-2A7BOWBMRMBGMAOP), excluding join and identifying the busiest player. Keep burst rates separate.
