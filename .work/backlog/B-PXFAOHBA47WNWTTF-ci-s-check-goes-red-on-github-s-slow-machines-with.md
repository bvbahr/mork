---
created: 2026-12-31
---

# B-PXFAOHBA47WNWTTF CI's check goes red on GitHub's slow machines, with every step passed

## Why
CI's Check step holds the pre-commit check's 60 s budget, and GitHub's machines differ by half. Over twelve runs of 2026-12-30 and 31 the check took 38 to 44 s on the fast ones and 52 to 64 s on the slow ones, where even the formatting takes 19 to 23 s instead of 12 to 15. One run (52967217131) went red at 64 s with every step passed, and was run again; two more stood at 60. A red for the machine's speed blocks a merge for half an hour and teaches us to run reds again, which is why the owner took the suite's budget off CI (D-4DCUEZRCVRYPM5K4). The check's own was left there, and that decision doesn't name it.

## Done-when
- A run whose steps all pass is not red for the runner's speed
- The check's growth is still seen, on a machine whose speed we know; the pre-commit hook keeps its 60 s

## Notes
TODO
