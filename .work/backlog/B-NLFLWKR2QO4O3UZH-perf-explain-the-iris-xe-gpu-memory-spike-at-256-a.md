---
created: 2026-12-12
---

# B-NLFLWKR2QO4O3UZH perf: explain the Iris Xe GPU memory spike at 256 actors

## Why
On Iris Xe at 85ccf750cb the GPU reading alone broke the frame budget at 256 actors: 1,388–1,630 MB in three separated runs, against 153–174 MB at other rungs including larger ones. The fixed client buffers and flat process residency do not explain it. The drm-total sum may include cached, purgeable driver buffers.

## Notes
Repeat 256 with neighbouring rungs on Iris Xe, recording the fdinfo fields separately at client/src/platform.c#gpu_memory_bytes. Establish whether resident less purgeable better represents use before changing the KPI. B-FOYAMUIRWG6ZJ7LT is different: no reading on the reference machine.
- Deferred outside horde (2026-12-15 backlog cull): an off-reference GPU memory anomaly on Iris Xe, not an established horde blocker (PILLARS judges on the reference machine); pick it up if it recurs on the reference machine or a player's.
