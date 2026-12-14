---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'everything PLAN.md S6 lists under Adds, Deletes and Edits is in the tree: one run table in tools/harness, harness runs --list/--measurements/--drawn/--recorded answering for bundle-run.sh, budget.sh''s budget_run_measures asking the harness, the lists gone from bundle-run.sh'
  - unit tests of the table's answers replace measure-test.sh's reclassed cases, including a run taken out of the measurements neither waiting nor being judged; measure-test.sh's measures rows and checkout.rs's CI tests pass
  - D-C7EIVDWGT2AQC2Z7 is superseded and D-EO3FNQ5PABCIKKM3's lists clause amended (owner's Q3), with the PILLARS Agreements row; check, analysis and the suite pass, the measured suite within 151 s
---

# task/harness-run-table

## Purpose
harness-process step S6: bundle-run.sh's run lists move into one table in the harness (PLAN.md S6, owner's Q3).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
