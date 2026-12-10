---
created: 2026-12-10
priority: '1'
---

# B-CL5LKDCO7HXV6JC7 Win back CI's margin: the non-drawn suite steps reach 105 s of their 105 s budget

## Why
D-4DCUEZRCVRYPM5K4 holds CI's non-drawn steps to 105 s, set about ten seconds over the slowest runs then. On 2026-12-10 four branch runs took 94, 105, 105 and 108 s (CI 48491484068, 48488545529, 48500789740 green; 48497951828 red on task/content-fetch at 108 s with every test passing), so the margin is gone and any branch adding tests goes red on time alone. The decision's answer is cheaper or moved tests, not a raised budget.

## Notes
Start from nextest's per-test times in a recent CI log (`gh run view <id> --log`): the slowest tests and steps by share of the 105 s, the server world tests first (several run 10–22 s each), then whether the doc tests, asan runs or the C client steps can be cheaper. Measure the CI time before and after on two runs each. Raising CI_TEST_BUDGET_SECONDS is the owner's call, not this item's.
