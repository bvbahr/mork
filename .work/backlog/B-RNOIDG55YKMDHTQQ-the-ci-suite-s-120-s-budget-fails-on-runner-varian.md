---
created: 2026-12-08
---

# B-RNOIDG55YKMDHTQQ The CI suite's 120 s budget fails on runner variance

## Why
The suite took 125 s of 120 on one CI run of green-ci's trim with every test passing: the software-drawn window smoke step took 31 s against its usual 16-18 s on a runner slow throughout (build 108 s against 99). The identity follow-ups passed at exactly 120 s. The budget is meant to catch a suite that grows, and now trips on a shared runner's speed.

## Notes
Raised with the owner on 2026-12-07, no answer yet. Recommended: hold CI to the budget for the test steps (the Rust step is 64 s after the trim) and judge the whole suite's wall time on rob1; or keep 120 s for everything and re-run the odd red; or raise CI's budget (about 140 s). mise.toml TEST_BUDGET_SECONDS, scripts/budget.sh.
