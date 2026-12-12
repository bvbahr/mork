---
created: 2026-12-12
---

# B-5YXUBVC4V242NBUN Exercise repair in the lossy dig test without betting on a fixed edit script

## Why
The lossy dig test in server/tests/world.rs requires a refetch or a differing digest after a fixed script. Neither is guaranteed (L-OJPOCCNQOQVTWHVY).

## Notes
- task/flake-hunt: reuse bounded edits until either outcome, with a HangGuard and agreement checked each round as in the lossy world edit test.
- The same concern was raised for roof. At 35c4df61 roof::lay_and_lift checks settled light and column state, not a minimum loss or repair count. No retry needed there.
