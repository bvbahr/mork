---
created: 2026-12-09
priority: '2'
---

# B-TEIZW36Y6DWYEOAT Deploy's runs take the target's lock through budget_wait_quiet

## Why
quiet-before-lock moved the measured suite's wait for quiet out from under its lock, and the suite takes the lock itself. Deploy's runs still wait under a lock the caller took (deploy's `locked exclusive` wrapper and budget_wait_quiet's wait-under-the-caller's-lock mode), so two ways of waiting remain: deploy's runs should take the target's lock themselves with `budget_wait_quiet … take`, after which that mode and the wrapper go (D-4DCUEZRCVRYPM5K4).

## Notes
TODO
