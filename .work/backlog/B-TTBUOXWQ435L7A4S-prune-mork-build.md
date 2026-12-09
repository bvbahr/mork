---
created: 2026-12-09
---

# B-TTBUOXWQ435L7A4S Prune MORK_BUILD

## Why
prune-builds removes only the folders of checkouts that are gone (scripts/prune-builds.sh). Nothing prunes the third-party store, nor what O2 orphaned in the checkouts' folders that remain.

## Notes
- Remove store keys no pin names, <key>.XXXXXX folders a killed build left in the store, and, in the checkouts' folders that remain, the deps, <variant>/vendor and luau-analyze folders that O2 orphaned. Folders of checkouts that are gone are prune-builds' (scripts/prune-builds.sh).
