---
created: 2026-12-09
---

# B-TTBUOXWQ435L7A4S Prune MORK_BUILD

## Why
Nothing prunes MORK_BUILD: on rob1 it holds 35 folders, 68 GB.

## Notes
Remove store keys no pin names, <key>.XXXXXX folders a killed build left in the store, folders of checkouts that are gone, and, in the rest, the deps, <variant>/vendor and luau-analyze folders that O2 orphaned.
- Remove store keys no pin names, <key>.XXXXXX folders a killed build left in the store, and, in the checkouts' folders that remain, the deps, <variant>/vendor and luau-analyze folders that O2 orphaned. Folders of checkouts that are gone are prune-builds' (scripts/prune-builds.sh).
