---
date: 2026-12-10
read_if:
  - a scripts/ check that pipes into grep flakes only from an agent shell
  - you call grep from a script under pipefail
refs:
  - scripts/budget.sh#budget_run_listed
  - scripts/deploy.sh#runs
---

# L-XWVFCA7F3VPDMFXR Under pipefail an early grep match can fail the check even without a shell wrapper

## Observation
Some agent shells export a `grep` function (an ugrep wrapper) into child bash. A run-list check failed about 13 times in 300 from an agent shell but not from a login shell. That comparison alone does not isolate the wrapper.

Even with the real binary, the old deploy check failed under load with statuses `141 0`: `grep -q` found the name and quit while `printf` was still writing. SIGPIPE made the pipeline fail under `pipefail`. The here-string had no failures in 24,000 trials.

## Why it matters
`command grep` bypasses an exported function, not the pipe race. A here-string for an existing list or a reader that consumes the entire pipe avoids mistaking an early match for a missing name.
