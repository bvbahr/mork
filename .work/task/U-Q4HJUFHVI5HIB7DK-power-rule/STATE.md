---
phase: execute
awaiting: owner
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
Keep a change in laptop power from looking like a change in the game's costs. Establish whether the existing budgets hold at the owner's chosen setting.

## Scope
In: the locked reference measurement verdict, its tests and a full scenarios comparison with the balanced anchor.
Out: changing host settings, budgets or the suite's measuring host policy. The lead pins after review.

## Context & constraints
The stamp already refuses changes during a run. Judge its initial power in the same verdict as the governor, before workload failures, without adding a shell gate (D-V5L3RY3OGNJDL3DT).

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
Awaiting the owner: set the reference machine's firmware profile to performance (root: write performance to /sys/firmware/acpi/platform_profile; it does not survive a reboot unless made persistent) and say when it is ready. Then the full measured scenarios run at performance, compared with the balanced anchor, and branch CI. The rule is not merged before that: while the machine stays balanced it would void every new locked measurement, daily runs included. The balanced anchor itself stays comparable.

## Evidence
- Read-only check: the reference machine reported `balanced`, `Mains` online and CPU governor `powersave`. The firmware offers `performance`; its selector is root-owned mode 0644, not writable by the deploy user. No `powerprofilesctl` was found. The scripts read the setting, not set it. No host change or deploy.
- `tools/harness/src/verdict.rs`: the locked gate test covers balanced and absent profile, battery, undescribed mains and omitted supply, with unlocked and non-measuring controls. The suite test counts a stamp without laptop power settings. The existing stamp checks still refuse unknown and changed power.
- `mise run check` passed (33 s of 60, 37 s wall); `mise run test` passed unmeasured (107 s of 151, 203 s wall including builds; Rust 971 passed, 11 skipped in 43 s; measurement glue 9 s). `dev-proc check` passed. Branch CI pending.
- Balanced anchor: 20261212T224335Z, identified through the scenarios store. No replacement pinned.
- Review (astra, 2026-12-13): merge once the performance run exists; no must; the hold's rationale corrected (merging voids new balanced measurements, not the anchor).

## Harvest
- [ ] decision: update D-V5L3RY3OGNJDL3DT for the owner's locked reference power rule; the separate suite host keeps its own policy.
- [ ] learning: correct L-AHDU7P6UGMQZ33RI: absent mains now voids a locked reference measurement, including an unrecognised USB supply.
- [ ] perf: no game-path change. The gate judges a stamp after measurement. The full scenarios comparison is still owed.
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-13 initialized
- 2026-12-13 phase initialize → execute
- 2026-12-13 checked the locked power verdict and its controls locally. Reference settings inspected read-only; held on the owner for the firmware change.
