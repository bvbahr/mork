---
created: 2026-12-18
---

# B-4OQQ2UZS2VYSMK4C The push of two on one point uses movement's sine and cosine, not the host's

## Why
When two pursuers stand on one point, `Crowd`'s push picks a direction from a golden-ratio turn using the host's `cos` and `sin`. It is only a tiebreak for a case of measure zero and the sim is deterministic per build, so nothing is wrong today. Movement's own frame uses `heading_sin_cos`, whose results can differ from the host's in rounding (a review found 63 against 64 at one yaw, which is why the joined push now uses movement's), so one rounding rule for everything the push feeds into movement is the cleaner state.

## Done-when
- The on-one-point direction is derived through `heading_sin_cos` from a yaw, or an exact table, and the module test `two_on_one_point_are_pushed_opposite_ways_and_the_same_ways_every_time` still holds.
- Or the owner names the host call acceptable and the note is dropped.

## Notes
refs: server/src/nav/separation.rs#Crowd
