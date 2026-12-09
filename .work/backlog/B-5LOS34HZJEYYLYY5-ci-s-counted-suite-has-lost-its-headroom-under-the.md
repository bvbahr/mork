---
created: 2026-12-09
priority: '1'
---

# B-5LOS34HZJEYYLYY5 CI's counted suite has lost its headroom under the 105 s budget

## Why
D-4DCUEZRCVRYPM5K4 holds CI's counted steps to 105 s, "about ten seconds over the slowest" run it was set on. That margin is gone: main's batch38 run 48260931457 counted 103 s, and task/measure-gate after merging main counted 107 s on a slow runner (48264358569, its build 119 s against 90 s before), failing Test with every check green. Any slow runner can now fail main.

## Notes
- Per D-4DCU the fix is the suite, not the budget: find which counted steps grew since the budget was set (the per-step times CI prints, across the runs since), and make them cheaper or move a test that cannot fit to a named suite run on purpose. Raising CI_TEST_BUDGET_SECONDS is a change of D-4DCU's figure and only on purpose, with the evidence.
- stamp-test took 12 to 15 s across these runs.
