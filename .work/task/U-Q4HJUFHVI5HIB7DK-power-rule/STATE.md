---
phase: finalize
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
Merge, close.

## Evidence
- Read-only check: the reference machine reported `balanced`, `Mains` online and CPU governor `powersave`. The firmware offers `performance`; its selector is root-owned mode 0644, not writable by the deploy user. No `powerprofilesctl` was found. The scripts read the setting, not set it. No host change or deploy.
- `tools/harness/src/verdict.rs`: the locked gate test covers balanced and absent profile, battery, undescribed mains and omitted supply, with unlocked and non-measuring controls. The suite test counts a stamp without laptop power settings. The existing stamp checks still refuse unknown and changed power.
- `mise run check` passed (33 s of 60, 37 s wall); `mise run test` passed unmeasured (107 s of 151, 203 s wall including builds; Rust 971 passed, 11 skipped in 43 s; measurement glue 9 s). `dev-proc check` passed. Branch CI pending.
- Balanced anchor: 20261212T224335Z, identified through the scenarios store. No replacement pinned.
- Review (astra, 2026-12-13): merge once the performance run exists; no must; the hold's rationale corrected (merging voids new balanced measurements, not the anchor).
- Rebased onto main 65cc588d (2026-12-14): check 17 s of 60, suite 91 s of 151 (unmeasured, build host).
- Measured at performance (2026-12-14): 20261214T205359Z-scenarios at 984bd691, every stamp 'power profile performance, on AC', governor powersave, others 0.7–1.3 %; all 15 budgets held, tightest system.max 2971 of 3000 us (99 %), join 73 %, world.tick 67 %. 37 figures worse than the balanced anchor 20261212T224335Z (32ca1bdb), which mixes about 220 commits with the profile change. Astra reviewed (pin, merge after CI, no Must): possible regressions for the owner are frame-unsynced.system.max (a 2.9 ms terrain cull spike), frame-players.worker-latency.p99 2.98 s vs 1.82 s (queue peak 5188 vs 3889), build traffic +22 % per applied build; server.block.per_character 858 B is play-fraction storage, already so at balanced. Pinned 20261214T205359Z-scenarios as the anchor. Branch CI 49390395736 green.

## Harvest
- [x] decision: D-V5L3RY3OGNJDL3DT updated: the reference machine's power is judged; the suite's host is not
- [x] learning: L-AHDU7P6UGMQZ33RI corrected: absent mains voids a locked reference measurement
- [x] perf (closing commit): no game-path change; the budgets re-established at performance, anchor 20261214T205359Z-scenarios
- [x] backlog: the frame's system.max at 99 % and frame-players' worker-latency queueing, from the performance run (recorded at close)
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
- 2026-12-14 phase execute → finalize
