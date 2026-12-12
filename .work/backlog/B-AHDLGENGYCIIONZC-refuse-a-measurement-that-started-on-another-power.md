---
created: 2026-12-04
needs: owner
---

# B-AHDLGENGYCIIONZC Refuse a measurement that started on another power profile or supply

## Why
Every run that measures (scripts/budget.sh#budget_run_measures) is void on load, an unverified stamp and a measured run's governor, through budget.sh's gate and the harness's verdict, but no run is judged on the power profile and supply it started with, so one taken at performance or on battery still passes as evidence for a budget. Every unit judges its performance on the reference machine's numbers (D-N7G7P7MV55V2NHX2), and its loaded runs showed what an unjudged condition costs (L-KJ3JEKDUXOPNVGSC).

## Notes
perf. Left: a power rule beside the governor rule (tools/harness/src/verdict.rs, `powersave`, `why_void`, which records the profile and supply without judging them). The stamp already refuses a profile or supply that changed during a run (tools/harness/src/stamp.rs); nothing voids one that started at performance or on battery. No profile is required of the reference machine yet (D-V5L3RY3OGNJDL3DT): which profile and supply count is the owner's to set before the rule is written. Plasma's power daemon can switch the profile by itself. The rule is one judgement in the verdict the gate already calls, so it needs no part of harness step 2 (B-TFJJWMMNKLCORSTS).
- Gated on the owner (2026-12-12): which power profile and supply count on the reference machine is theirs to set (D-V5L3RY3OGNJDL3DT); to be asked on a review sheet.
- Asked on drive-calls/2026-12-12-power-rule.ask.json (profile, supply), recommendation reviewed by astra (revise, applied).
