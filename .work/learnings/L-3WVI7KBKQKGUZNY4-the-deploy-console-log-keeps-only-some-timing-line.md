---
date: 2026-12-07
read_if:
  - you look for client timing lines from a rob1 deploy run
refs:
  - scripts/deploy.sh
---

# L-3WVI7KBKQKGUZNY4 The deploy console log keeps only some timing lines

## Observation
worker-job, worker-latency, column-job and edit-shown appear in the run's client log, not the deploy console log.

## Why it matters
Look in the run's client log before concluding a timing was not taken.
