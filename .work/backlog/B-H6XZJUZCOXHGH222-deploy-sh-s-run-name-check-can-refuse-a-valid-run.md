---
created: 2026-12-11
---

# B-H6XZJUZCOXHGH222 deploy.sh's run-name check can refuse a valid run under pipefail

## Why
deploy.sh once refused a valid run (`deploy: usage`, exit 2, "frame" among the runs it listed) with nothing run. Its name check pipes the list into `grep -qx` under pipefail; grep quits at the match, and printf, still writing the rest of the list, can die of the closed pipe, failing the pipeline. A rerun went through. A comparison script must otherwise retry a usage error, which hides a real one.

## Notes
From task/check (U-FBJNSHRLHO5E46EF). Matching the name without a pipe (a `case` over the list, as bundle-run.sh does) removes the race.
