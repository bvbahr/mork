---
created: 2026-12-10
---

# B-AAVDLNVTO6BCGBSV A refused build's swing cut follows only the newest build

## Why
Of two builds sent close together, an earlier one landing late stands for the newer, which then swings on though denied (capi/src/remotes.rs#hear_own_build). Tracking each build would need the landed build's seq on the wire.

## Notes
From task/first-person-calls. Rare in play (two clicks within a round trip, the first applied late); worth it only if seen.
