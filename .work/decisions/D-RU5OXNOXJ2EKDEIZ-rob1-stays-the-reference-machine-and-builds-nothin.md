---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you set or check a performance budget
  - you measure frame, tick or memory costs
  - a criterion names a machine to measure on
  - you deploy a run to the reference machine
  - you set up a host to build mork
refs:
  - scripts/deploy.sh
  - scripts/bundle-run.sh
  - scripts/budget.sh#budget_run_verdict
  - scripts/env.sh#display_needed
supersedes:
  - D-XOGMLIGS5HT6DYH4
---

# D-RU5OXNOXJ2EKDEIZ rob1 stays the reference machine and builds nothing; the agents' host builds

## Context
The owner moves mork's agents off rob1 (2026-12-10, the host-switch sheet). D-XOGMLIGS5HT6DYH4 made rob1 both the build host and, while britkab2 is under maintenance, the reference machine. Answering the sheet: "rob1 stays the reference machine" and "rob1 will not be used for building".

## Decision
- rob1 (i7-6820HQ, Radeon HD 8890M, 32 GB) stays the reference machine until the owner says otherwise; the game's budgets (D-CBCY4M2MH23FPM7A, confirmed there by the owner on 2026-12-10) are judged there. AGENTS.md's Drive and this decision alone name it; records and code say "the reference machine" in a present claim, while a dated measurement may keep the name of the machine it ran on (the owner, 2026-12-15, B-THWL2U7EGBVZKMYO).
- rob1 builds nothing. The build host is the host the agents run on, named in that host's untracked `AGENTS.local.md`. D-4DCUEZRCVRYPM5K4's suite budget is judged not there but on the measuring host (D-P3OJF4OCK3VFPXCE).
- A measurement runs as before, through `mise run deploy <unit> <run>`: deploy builds on the build host, ships the bundle to rob1 and runs it there, the build host's config pointing `MORK_DEPLOY_HOST` at rob1 and `MORK_DEPLOY_LOCK` at rob1's measurement lock. rob1 is shared with other projects' sessions: a measured run waits for a quiet machine through budget.sh's gate and is void on load during it (D-4DCUEZRCVRYPM5K4's 7 %, D-I3UKZSZE2QMU7C2C); a void run is reported as void, never as a number. It draws on agent1's X display :0 with the compositor off (D-NBONQOCRU2UWE2FN); power as the stamp records.
- Numbers keep the machine they ran on. Suite times from rob1 as build host are not compared with the measuring host's (D-P3OJF4OCK3VFPXCE).

## Why
Keeping the reference machine keeps every measurement taken so far comparable with the next, and the budgets were set on rob1's numbers. Deploy already separates building from measuring, so moving the agents changes only the hosts' config, not the scripts.

## Consequences
- The new build host needs ssh access to rob1 for deploy, set up by the owner.
- The suite's budget meets new hardware; its first counted run on the measuring host is its new baseline (D-P3OJF4OCK3VFPXCE), and a miss there is the owner's call: 151 s since 2026-12-11 (D-4DCUEZRCVRYPM5K4).
