---
created: 2026-12-08
priority: '2'
---

# B-3VBG523NB37VQMDO Rename the near view: the mark becomes connect-to-near-meshed, and the code says "the near part of the view distance"

## Why
The near view (the part of the view distance meshed voxel by voxel) and the bench mark `connect-to-near-view` keep "view", which the owner's calls of 2026-12-08 kept for the C API's borrowed snapshot and the UI's view model, and its counterpart "far view" is a fourth use. The owner called the rename (D-WBK5FRXWG7ZVCJJW); until the code follows, agents copy the old names.

## Notes
Found by task/naming-calls (U-VRQ5WAI6APVLYGPS). Owner, 2026-12-09 (drive-calls/2026-12-09-backlog-curation, near-view): rename. The mark becomes connect-to-near-meshed, prose says "the near part of the view distance", and "far view" becomes "the whole view distance". The identifiers near_chunks, near_resident and near_meshed stay, as does the client's `visit->near_meshed`. The mark's series breaks: no decision, learning, budget or unit cites a connect-to-near-view figure, and frames.sh only checks that the line is printed. The records' "far view" was fixed with the call; what is left is code and tests:
- The mark: `report_mark("connect-to-near-view", …)` (client/src/visit.c) and its check (scripts/frames.sh).
- Prose: the comment in client/src/visit.h ("near view").
- Test names and strings: core/src/replica.rs#the_near_view_is_the_part_of_the_view_distance_meshed_voxel_by_voxel and server/tests/world.rs's `stand_until("the near view", …)`.
