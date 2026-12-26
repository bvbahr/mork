---
created: 2026-12-25
---

# B-W2JWMEKMSA7IT4TE Walks in the scenarios ask that every fresh clock lets an input go

## Why
The schedule sends nothing while the lead shrinks, so after one slow round trip a fresh clock can be skipped. The walk scenarios take a send for granted there, and on a busy host one of them can fail for it and cost a suite run before a merge.

## Done-when
- No walk scenario's outcome hangs on whether one fresh clock lets an input go.

## Notes
- `server/tests/scenarios/walk.rs` at 4db6fdd29: lines 111, 828, 840, 927 and 1130 take the send for granted, and the comment at 101 to 103 says more than the rule holds. The eight tries at a block in the player's own box (946 to 975) can each be used up by a late part.
- Read from the code by the reviewer of the busy-host tests (shelf `briefs/busy-host-tests-review-result.md`, point 5). None of these has been seen to fail.
- The rule is `Schedule::claim`'s in `core/src/predict.rs`. The stamping test in `capi/tests/c_api.rs` was mended by asking at the tick the last attempt was for.
