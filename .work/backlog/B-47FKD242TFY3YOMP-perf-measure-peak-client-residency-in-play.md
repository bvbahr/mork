---
created: 2026-12-12
---

# B-47FKD242TFY3YOMP Perf: measure peak client residency in play

## Why
Session freeze and exit readings do not bound in-play residency against 2 GiB. U-25AUAKLX5ZM3LGZ3 saw 252,084,224 B and 140,488,704 B respectively, but the scenario evidence omits the client's in-play RSS readings.

## Notes
Perf: report the play window's resident high-water mark with its scope and source. Distinguish a maximum of periodic samples (client/src/window_main.c, mork_core_frame_resident) from a peak that includes transients between samples.
