---
created: 2026-12-10
priority: '1'
---

# B-QBEDHTUZT6FDNUK2 The trials stop labelling the confirmed budgets deferred

## Why
The trials label four budgets as deferred (`deferred_by` in `tools/harness/trials.json`, carried into the report and its wording by `tools/harness/src/trial/report.rs`), from when the owner's GPU and memory call was open. The owner confirmed them on rob1's Radeon (2026-12-10, D-CBCY4M2MH23FPM7A), so a trial report that calls them deferred now says what is no longer so.

## Notes
Remove the label from the four budgets, and the field, its report entry and its wording from the harness, rather than leave a field nothing sets; slice/limits' DESIGN.md example (`"deferred_by"`) and its "qualifies it" line follow. One way: the report names the budget and its record, as for the others.
