---
created: 2026-12-08
---

# B-3VBG523NB37VQMDO Rename the near view and the connect-to-near-view mark, breaking its series, or keep them

## Why
The near view (the part of the view distance meshed voxel by voxel; `near_chunks`, `near_resident`, `near_meshed` in core/src/replica.rs) and the bench mark `connect-to-near-view` (client/src/visit.c, scripts/frames.sh) keep "view", which the owner's calls of 2026-12-08 kept for the C API's borrowed snapshot and the UI's view model. Renaming the mark breaks its series of measurements; keeping it leaves one more meaning of "view". The records' "far view" (D-ZNEPML7YU2PGJMU4, L-CXZSX7O7KT4JLZLZ) is its counterpart and follows the same call.

## Notes
Found by task/naming-calls (U-VRQ5WAI6APVLYGPS). An owner call: rename with a break in the mark's series, or keep.
- Owner, 2026-12-09 (drive-calls/2026-12-09-backlog-curation, near-view): rename. The mark becomes connect-to-near-meshed, prose says 'the near part of the view distance', and the records' 'far view' becomes 'the whole view distance'. The identifiers near_chunks and near_meshed stay.
