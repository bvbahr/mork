---
created: 2026-12-28
priority: '2'
---

# B-GV262UC64RXJISS3 The load scenario's edit burst can end unevenly and fail its own check

## Why
`p256.burst` of the whole load scenario demands that the desk is given a full tick's edits on every tick of the burst. On 2026-12-28 a run on the reference machine (building-plans at cc4cee8ee, run 20261228T205647Z-scenarios) failed on it alone: the last ticks took 44, 36 and 12 edits. The fault is the test's. Each of its four callers holds a fixed quarter of the 4,096 edits and has at most 22 out at once, so one that falls behind keeps its last edits back. Nine earlier runs had no such tick. A failed run costs 36 minutes of the reference machine, and none of its budgets is judged.

The branch `task/burst-callers` holds a start that was stopped by its review: callers take the next edit from one shared counter (5597d88b5; shared by `pursuit.rs` and `besieged.rs`), which leaves each at most one edit in hand, taken and not yet asked. Its rule for the burst's end (4eb3cab99) lets a desk pass that sits idle with up to 87 edits left, so it does not go in as it is.

With the shared counter the demand can be exact: a tick after the first is short where it took fewer than the smaller of the desk's cap and the edits left before it less one for each caller. So 44, 3, 1 passes, and 44, 0, 44, 4 and 44, 36, 12 do not.

## Done-when
- With one caller made to fall behind (400 ms at its 500th edit), the burst has no short tick, and with the fixed quarters it has.
- A test holds the rule for the endings above and for a short tick in the middle.
- The siege's burst (`b256`) asks its edits the same way and is judged by the same rule.

## Notes
TODO
