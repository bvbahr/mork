---
created: 2026-12-09
priority: '3'
---

# B-N7MC2NFCUIOBNE52 Evidence frame runs are neither waited for nor judged void

## Why
doll-close is evidence, not a measurement (bundle-run.sh's measurements list leaves it out), yet frames_run on a real display judges it void by load (scripts/frames.sh#frames_verdict): frames_run takes whether the run measures from its caller's display, not from the run. So an evidence run is not waited for (task/deploy-lock) but can still be voided.

## Notes
frames_run is told whether its run measures (the measurements list, or an argument), so evidence runs are neither waited for nor judged; a software frame run under deploy, which waits today, follows the same answer.
