---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - On CI the budget counts only the suite's test steps, not the software-drawn window and client steps whose time swings with the runner; their limit is set from the recorded CI runs with headroom and named in mise.toml
  - The whole suite's wall time is held to TEST_BUDGET_SECONDS where it is judged, on rob1; the scripts say which budget applies where and why
  - A decision record states the split, with the owner's call (2026-12-08)
  - CI green on the branch
---

# task/ci-budget

## Purpose
Owner's call 2026-12-08 (sheet drive-calls/2026-12-08-startup-budget, suite-budget-variance: budget-test-steps): budget the test steps on CI and judge the whole suite's time on rob1, so runner speed stops blocking merges.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-RNOIDG55YKMDHTQQ The CI suite's 120 s budget fails on runner variance

### Why
The suite took 125 s of 120 on one CI run of green-ci's trim with every test passing: the software-drawn window smoke step took 31 s against its usual 16-18 s on a runner slow throughout (build 108 s against 99). The identity follow-ups passed at exactly 120 s. The budget is meant to catch a suite that grows, and now trips on a shared runner's speed.

### Notes
Raised with the owner on 2026-12-07, no answer yet. Recommended: hold CI to the budget for the test steps (the Rust step is 64 s after the trim) and judge the whole suite's wall time on rob1; or keep 120 s for everything and re-run the odd red; or raise CI's budget (about 140 s). mise.toml TEST_BUDGET_SECONDS, scripts/budget.sh.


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
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
