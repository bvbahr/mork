---
date: 2026-12-04
read_if:
  - you change MORK_DEPLOY_ENV or another host setting for one run
refs:
  - scripts/deploy.sh
---

# L-K3FEC5WH6R4XQPTT mise's env wins over the same variable given on the command line

## Observation
A variable the host's mise config sets is not overridden by `NAME=value mise run …`: the task sees the config's value. `mise exec -- env NAME=value <script>` changes it for one run.

## Why it matters
A one-off deploy without DRI_PRIME silently ran on the Radeon anyway; only the stamp showed it.
