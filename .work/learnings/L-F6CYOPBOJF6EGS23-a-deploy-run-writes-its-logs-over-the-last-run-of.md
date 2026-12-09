---
date: 2026-12-08
read_if:
  - you deploy several runs of one kind to the reference machine to compare them
refs:
  - scripts/deploy.sh
---

# L-F6CYOPBOJF6EGS23 A deploy run writes its logs over the last run of the same unit and run name

## Observation
deploy.sh brings each run's logs back to one folder named after the unit, the bundle's name and the run, and empties that folder first. Repeated runs of one measurement from one build each replaced the logs of the run before.

## Why it matters
A comparison over repeated runs copies each run's logs out (to the scratchpad or the evidence's folder) before the next deploy of the same run starts.
