---
date: 2026-12-15
read_if:
  - naming a method a test calls, or the wall check flags a name
refs:
  - scripts/wall-check.sh
  - core/src/held.rs#go_quiet
---

# L-GGEXNBGUUIMCNMKW The wall check reads any .age in test code as a wall statistic

## Observation
The wall check reads any `.age` in test code as a statistic the server keeps in wall time, so a method of that name on a step counter (the held intent going quiet) was flagged as a wall-time assertion.

## Why it matters
A method named for what it does (`go_quiet`) passes; a name that shadows a wall statistic is renamed rather than allowlisted.
