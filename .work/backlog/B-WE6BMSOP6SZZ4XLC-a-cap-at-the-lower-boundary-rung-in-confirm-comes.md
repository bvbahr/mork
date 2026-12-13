---
created: 2026-12-11
---

# B-WE6BMSOP6SZZ4XLC A cap at the lower boundary rung in Confirm comes out unsettled: an unstated walk rule to settle

## Why
The walk asks only the upper boundary rung for a cap among Confirm's runs (tools/harness/src/trial/walk.rs `find`). A cap at the lower rung, by memory, by the join or by the view not kept whole three times in a row, leaves the lower rung not holding in all its runs, so the limit comes out `unsettled` and the trial exits 0, not as the cap; with several limits, a later one may go on running rungs above a rung that capped in Confirm. No document states this rule, and no run has shown it; the test `a_cap_at_the_lower_boundary_rung_in_confirm_leaves_the_limit_unsettled` holds it as it is. Settle whether a cap at the lower rung is the cap there (the limit below it), and record the rule in a decision and `tools/harness/src/trial/walk.rs` (`slice/limits` is closed).

## Notes
Found by pi's recheck of task/view-unwhole (U-4K5XRS4XPRSRJPTF); it predates that unit, for every cap kind.
