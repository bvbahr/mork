---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - no budget in tools/harness/trials.json carries a deferred label, and the harness neither reads nor reports one (no `deferred_by` in tools/harness)
  - a trial report names each budget with its record (D-CBCY4M2MH23FPM7A) the same way, and the harness tests that read the report pass on CI
  - slice/limits' DESIGN.md example and wording match the report's new shape
---

# task/budget-labels

## Purpose
The owner confirmed D-CBCY4M2MH23FPM7A's GPU and memory budgets on rob1's Radeon (2026-12-10), so trial reports stop calling four of them deferred.

## Scope
In: trials.json's four labels; the field and its wording in tools/harness/src/trial (plan, report) and their tests; slice/limits' DESIGN.md lines 130-134, 209-212 and 228-231.
Out: any budget's value; other report fields.

## Context & constraints
On main the label is read in `tools/harness/src/trial/report.rs` (lines near 81, 235, 291-295) and declared with the plan's budgets. Validation on GitHub Actions (`ci.yml` on the branch); locally only targeted `cargo test -p` of the harness crate.

### Origin
Promoted from backlog: B-QBEDHTUZT6FDNUK2 The trials stop labelling the confirmed budgets deferred

### Why
The trials label four budgets as deferred (`deferred_by` in `tools/harness/trials.json`, carried into the report and its wording by `tools/harness/src/trial/report.rs`), from when the owner's GPU and memory call was open. The owner confirmed them on rob1's Radeon (2026-12-10, D-CBCY4M2MH23FPM7A), so a trial report that calls them deferred now says what is no longer so.

### Notes
Remove the label from the four budgets, and the field, its report entry and its wording from the harness, rather than leave a field nothing sets; slice/limits' DESIGN.md example (`"deferred_by"`) and its "qualifies it" line follow. One way: the report names the budget and its record, as for the others.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
