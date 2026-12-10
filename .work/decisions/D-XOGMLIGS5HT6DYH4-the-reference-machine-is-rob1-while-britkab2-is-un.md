---
status: accepted
date: 2026-12-10
read_if:
  - you set or check a performance budget
  - you measure frame, tick or memory costs
  - a criterion names a machine to measure on
  - you deploy a run to the reference machine
refs:
  - scripts/deploy.sh
  - scripts/bundle-run.sh
  - scripts/budget.sh#budget_run_verdict
  - scripts/env.sh#display_needed
supersedes:
  - D-I3IQ65MTM54VNXKW
---

# D-XOGMLIGS5HT6DYH4 The reference machine is rob1 while britkab2 is under maintenance

## Context
britkab2, the reference machine since D-I3IQ65MTM54VNXKW, is under maintenance and will be away for some time (the owner, 2026-12-10). Frontier work (night's task 1) needs its perf line measured now.

## Decision
- The owner's call (2026-12-10): rob1 (i7-6820HQ, Radeon HD 8890M, 32 GB) is the reference machine until the owner says otherwise. The game's budgets are judged there; AGENTS.md's Drive and this decision alone name it.
- A measurement runs as before, through `mise run deploy <unit> <run>`: the build host and the target are one machine, the host's config pointing `MORK_DEPLOY_HOST` at rob1 itself and `MORK_DEPLOY_LOCK` at rob1's measurement lock, so one way of measuring stays.
- rob1 is shared with other projects' sessions: a measured run waits for a quiet machine through budget.sh's gate and is void on load during it (D-4DCUEZRCVRYPM5K4's 7 %), as on any reference machine. A void run is reported as void, never as a number.
- D-CBCY4M2MH23FPM7A's budgets were set on rob1's numbers, so they are judged there again as set; the deferred GPU and memory call of D-I3IQ65MTM54VNXKW has no other GPU to choose between until britkab2 returns.
- Draws on agent1's X display :0 with the compositor off (D-NBONQOCRU2UWE2FN); power as the stamp records.

## Why
britkab2 cannot be reached; rob1 is where the budgets were first set, and keeping deploy as the one path means nothing in the scripts changes, only the host's config.

## Consequences
- Runs may wait long or be void while other projects load rob1; that is the cost of measuring on a shared machine, and the quiet gate keeps numbers honest.
- When britkab2 returns, the owner's call decides whether it is the reference machine again; this decision is then superseded.
