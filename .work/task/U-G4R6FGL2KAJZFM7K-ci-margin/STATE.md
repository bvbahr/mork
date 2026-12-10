---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the non-drawn steps' time on CI is at most 90 s on two consecutive runs of the branch, against 94-108 s on main's line (2026-12-10), with every test kept or replaced by one asserting the same
  - what was cut and what it bought is listed per test or step in Evidence, from nextest's per-test times on CI before and after
  - the build host's whole suite does not get slower; check and the full suite pass
---

# task/ci-margin

## Purpose
Win back CI's margin under the non-drawn steps' 105 s budget (D-4DCUEZRCVRYPM5K4) by making the slowest tests or steps cheaper, not by raising the budget.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-CL5LKDCO7HXV6JC7 Win back CI's margin: the non-drawn suite steps reach 105 s of their 105 s budget

### Why
D-4DCUEZRCVRYPM5K4 holds CI's non-drawn steps to 105 s, set about ten seconds over the slowest runs then. On 2026-12-10 four branch runs took 94, 105, 105 and 108 s (CI 48491484068, 48488545529, 48500789740 green; 48497951828 red on task/content-fetch at 108 s with every test passing), so the margin is gone and any branch adding tests goes red on time alone. The decision's answer is cheaper or moved tests, not a raised budget.

### Notes
Start from nextest's per-test times in a recent CI log (`gh run view <id> --log`): the slowest tests and steps by share of the 105 s, the server world tests first (several run 10–22 s each), then whether the doc tests, asan runs or the C client steps can be cheaper. Measure the CI time before and after on two runs each. Raising CI_TEST_BUDGET_SECONDS is the owner's call, not this item's.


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
