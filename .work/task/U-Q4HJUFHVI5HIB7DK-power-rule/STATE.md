---
phase: execute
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
A measured run is evidence for a budget only when the machine ran as the budgets assume, so the harness voids a run that did not start at the profile and supply the owner chose (performance, on AC).

## Scope
In: the power rule in the harness verdict beside the governor rule, with tests; amending D-V5L3RY3OGNJDL3DT; the measured anchor run at performance once the owner confirms the reference machine is switched.
Out: switching the reference machine's profile (the owner's); changing any budget's numbers.

## Context & constraints
The stamp already records the profile and supply and refuses a change during a run (tools/harness/src/stamp.rs); the verdict records them without judging (tools/harness/src/verdict.rs). Budgets' existing evidence was taken at balanced, so the first run under the new rule becomes the comparable anchor.

### Origin
Promoted from backlog: B-AHDLGENGYCIIONZC Refuse a measurement that started on another power profile or supply

### Why
Every run that measures (scripts/budget.sh#budget_run_measures) is void on load, an unverified stamp and a measured run's governor, through budget.sh's gate and the harness's verdict, but no run is judged on the power profile and supply it started with, so one taken at performance or on battery still passes as evidence for a budget. Every unit judges its performance on the reference machine's numbers (D-N7G7P7MV55V2NHX2), and its loaded runs showed what an unjudged condition costs (L-KJ3JEKDUXOPNVGSC).

### Notes
perf. Left: a power rule beside the governor rule (tools/harness/src/verdict.rs, `powersave`, `why_void`, which records the profile and supply without judging them). The stamp already refuses a profile or supply that changed during a run (tools/harness/src/stamp.rs); nothing voids one that started off performance or on battery. Plasma's power daemon can switch the profile by itself. The rule is one judgement in the verdict the gate already calls, so it needs no part of harness step 2 (B-TFJJWMMNKLCORSTS).
- Answered by the owner (2026-12-13, sheet `drive-calls/2026-12-12-power-rule.ask.json`, answers `2026-12-12-power-rule.answers.jsonl`, recommendation reviewed by astra): `profile=performance` (not the recommended `balanced`: the budgets' evidence taken at `balanced` must be re-established at `performance`), `supply=ac` (on AC, positively reported). Policy answered; implementation unblocked. Nothing yet confirms the reference machine was switched to performance, and D-V5L3RY3OGNJDL3DT still states the old rule, to be amended when the rule lands.


## Next
Design and implement the power-profile (`performance`) and AC-supply gate in `tools/harness/src/verdict.rs` beside the governor rule with tests for each void reason, amend D-V5L3RY3OGNJDL3DT to the new rule; then, once the owner confirms the reference machine runs at `performance` and reports AC, run a full measured `scenarios` pass there to establish the comparable pinned anchor.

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
- 2026-12-13 phase initialize → execute
