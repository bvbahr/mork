---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - a bundle deployed to britkab2.lan runs every bundle-run measurement and scenario there, with the logs brought back
  - the judged suite run (suite-stamp) and the mesh-job bench have counted runs on britkab2, compared with rob1's recorded figures
  - records, docs and scripts name the reference machine in one place; budgets judged on rob1 are re-judged or marked as rob1's
  - a decision records britkab2 as the reference machine and what a measured run there requires
---

# task/reference-machine

## Purpose
The owner (2026-12-09) set up britkab2.lan (Intel i5-8250U, 4 cores and 8 threads, 15 W, 7.6 GB, Debian 13, glibc 2.41) as the reference machine, because rob1 (i7-6820HQ, 45 W, 32 GB) is shared with other projects' sessions and too loaded to measure on (load 18 to 50 on 8 cores, 2026-12-08/09). ssh agent1@britkab2.lan with ~/.ssh/mork_deploy works; MORK_DEPLOY_HOST picks the target. Probed: quiet (load 0.00), platform_profile balanced, on AC, no Xvfb, no mise. Move measurement there; keep building on rob1.

## Scope
In: scripts/deploy.sh (the target's measurement lock, MORK_DEPLOY_LOCK: exclusive for the run, shared for shipping, fetching and removing; the build host's lock shared for the build, taken by deploy itself), scripts/stamp.sh (a `power` part: the firmware's platform profile and the mains supply; MORK_STAMP_SYS for a made-up machine), scripts/stamp-test.sh and scripts/budget.sh (their enforcement), the reference machine named once (AGENTS.md's Drive) and called by its role everywhere else in docs and code (PILLARS.md's "One reference machine"), counted runs of every bundle-run run and of mesh-p50's mesh_p50_bench on britkab2.
Out: the records (decisions, learnings, backlog, other units), which the lead edits on main from this unit's report; judging deploy's runs by load (B-AHDLGENGYCIIONZC); waiting for quiet before the lock (B-UCR4M424T5FAWCH3); running the suite on britkab2 (the bundle carries no Rust tests; see Harvest).

## Context & constraints
- britkab2 is a Plasma Wayland laptop: the owner's session is Xwayland :1 (bjorn's), :0 is sddm's greeter Xorg; agent1 is authorised on neither, so draw runs use Xvfb (the owner installed `xvfb`, 2026-12-09), and MORK_DEPLOY_ENV is empty for it.
- Builds stay on rob1 under `flock -s` on its measurement lock; nothing is installed on britkab2, no sudo, no settings changed. mise's config wins over the command line (L-K3FEC5WH6R4XQPTT), so runs here go through `mise x -- env MORK_DEPLOY_HOST=agent1@britkab2.lan MORK_DEPLOY_LOCK=mork-measure.lock MORK_DEPLOY_ENV= scripts/deploy.sh ...`.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
