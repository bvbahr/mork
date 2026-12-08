---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - On CI the budget counts every suite step but the software-drawn window steps, whose time swings most with the runner; their limit is set from the recorded CI runs with headroom and named in mise.toml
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
- Worker at ca0c3bd (task/ci-budget): budget.sh gains a drawn step kind counted only toward the whole suite; test.sh marks window-smoke and window-ui drawn; with MORK_CI=1 (ci.yml's Test step) the other counted steps are held to CI_TEST_BUDGET_SECONDS=105, else everything to TEST_BUDGET_SECONDS=120. Set from 19 CI runs of 2026-12-07 (15 green, 4 red on the budget alone): counted steps 79-94 s (median 87), the Rust step 59-76 s (median 64), the drawn pair 18-35 s green and 37-47 s in the red runs, the whole suite 102-120 green, 122-138 red; the 4 red runs count 83-91 s under the new rule. CI 47954179210 green: check 18 of 60 s, suite 110 s, counted 88 of 105 s. Fable review: correct, 105 honest; should-fixes (wording, kind names, stats out of mise.toml, when rob1 judges the whole suite) sent.
- Review fixes at 8bbf617: wording (CI leaves out what a runner swings most), kinds prepare|step|drawn_step with unknown kinds rejected, mise.toml one line per budget, the rob1 schedule (each overarching review and milestone measure) in mise.toml, test.sh and PILLARS. CI 47956161782 green: check 19 of 60 s, suite 116 s of the 120 held on rob1, counted 91 of 105 s. Merged as 21f9b1b.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-4DCUEZRCVRYPM5K4, superseding D-LLHSP6UXEYNJMLBR): the whole suite is judged on rob1 against TEST_BUDGET_SECONDS (120 s) at each overarching review and milestone measure; on CI (MORK_CI=1) every step but the software-drawn ones is held to CI_TEST_BUDGET_SECONDS (105 s, from the 19-run data in Evidence), so a shared runner's speed does not block merges. Owner's call 2026-12-08. Supersedes D-SBD2YLMUDS6ZXK2L's CI half (with the records sweep) and restates D-LLHSP6UXEYNJMLBR's machine; refs scripts/budget.sh, scripts/test.sh, mise.toml, .github/workflows/ci.yml
- [x] backlog (in task/review-doc-fixes, part 4 C10): mise-tasks/test's description leaves out the UI and window steps

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 phase execute → finalize
