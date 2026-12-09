---
date: 2026-12-09
read_if:
  - measuring one rung of a limits trial
refs:
  - tools/harness/trials.json
---

# L-FZJWGOXKLMO5GD3P One view-trial rung runs alone through deploy

## Observation
The trial driver cannot run chosen rungs, but one rung run alone is `mise run deploy <unit> frame-unsynced trial-view-<m>`, the same run the driver makes for that rung. A whole view trial is about 6 to 7.5 min a deploy, and a completed one gives three runs each of the two boundary rungs.

## Why it matters
A measurement about one or two rungs costs a fraction of whole trials when it runs the rungs alone.
