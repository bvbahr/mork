---
date: 2026-12-28
read_if:
  - you start a script's work in the background or run its steps at once
  - processes of a run are still there after Ctrl-C
refs:
  - scripts/budget.sh#steps_at_once
  - scripts/budget.sh#steps_end
---

# L-GXC3PD6OCM7Q3B6I A background job of a script ignores Ctrl-C, so a stopped run can leave its steps running

## Observation
A shell without job control starts a background command with SIGINT and SIGQUIT ignored, and a trap inside that command cannot undo it. On 2026-12-28 a Ctrl-C on a suite whose steps ran in the background left `integrate.sh` processes running. The suite before that, whose steps ran one after another, left 20 processes for about five seconds.

## Why it matters
A stopped run looks ended while its processes go on writing in run folders and taking the host's time, which a measurement beside it then counts as somebody else's.
