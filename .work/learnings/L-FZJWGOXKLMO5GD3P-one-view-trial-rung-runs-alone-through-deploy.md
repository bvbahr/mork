---
date: 2026-12-09
read_if:
  - measuring one rung of a limits trial
refs:
  - tools/harness/trials.json
  - tools/harness/src/trial/rung.rs#script
  - scripts/deploy.sh
---

# L-FZJWGOXKLMO5GD3P A view or actors rung runs alone through deploy

## Observation
A single `mise run deploy <unit> frame-unsynced trial-view-<m>` or `mise run deploy <unit> crowd <actors>` exercises the same load as that trial rung. An actors rung took 1–2 minutes with a built bundle. A whole view trial took 6–7.5 minutes.

## Why it matters
A measurement about one or two rungs costs a fraction of whole trials when it runs the rungs alone. Repeating the same deploy run for a unit and build replaces its logs even when the argument changes, so evidence from each repeat needs its own copy.
