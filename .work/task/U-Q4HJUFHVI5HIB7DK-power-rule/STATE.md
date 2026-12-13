---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-13
success_criteria:
  - a measured run void on load unless it started at firmware profile performance on AC positively reported, judged beside the governor rule, with tests for each void reason
  - 'the budgets'' comparability re-established at performance: a full measured scenarios run on the reference machine at performance passes or its misses are reported to the owner, and becomes the pinned anchor'
  - mise run check and mise run test pass; branch CI passes
---

# task/power-rule

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-AHDLGENGYCIIONZC Refuse a measurement that started on another power profile or supply

### Why
Every run that measures (scripts/budget.sh#budget_run_measures) is void on load, an unverified stamp and a measured run's governor, through budget.sh's gate and the harness's verdict, but no run is judged on the power profile and supply it started with, so one taken at performance or on battery still passes as evidence for a budget. Every unit judges its performance on the reference machine's numbers (D-N7G7P7MV55V2NHX2), and its loaded runs showed what an unjudged condition costs (L-KJ3JEKDUXOPNVGSC).

### Notes
perf. Left: a power rule beside the governor rule (tools/harness/src/verdict.rs, `powersave`, `why_void`, which records the profile and supply without judging them). The stamp already refuses a profile or supply that changed during a run (tools/harness/src/stamp.rs); nothing voids one that started at performance or on battery. No profile is required of the reference machine yet (D-V5L3RY3OGNJDL3DT): which profile and supply count is the owner's to set before the rule is written. Plasma's power daemon can switch the profile by itself. The rule is one judgement in the verdict the gate already calls, so it needs no part of harness step 2 (B-TFJJWMMNKLCORSTS).
- Gated on the owner (2026-12-12): which power profile and supply count on the reference machine is theirs to set (D-V5L3RY3OGNJDL3DT); to be asked on a review sheet.
- Asked on drive-calls/2026-12-12-power-rule.ask.json (profile, supply), recommendation reviewed by astra (revise, applied).
- owner (2026-12-13, sheet 2026-12-12-power-rule): profile=performance (not the recommended balanced: the budgets' evidence taken at balanced must be re-established at performance), supply=ac (on AC, positively reported).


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
- 2026-12-13 initialized
