---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'Every deploy run takes the target''s lock itself, before its script starts, through `budget_wait_quiet <run> … <lock> take` in scripts/bundle-run.sh: it waits for a quiet target without the lock, takes it exclusively, judges the load again under it, and the script it starts holds it on the descriptor it inherits; a measured frame run or world.sh does not wait a second time (budget_run_wait waits only for an unmeasured run)'
  - 'One way of waiting is left: budget_wait_quiet has no mode that waits under a lock its caller took (without take a run is unmeasured, holds no lock and is not judged by its governor), and deploy.sh''s `locked` has no exclusive mode; no script waits for quiet under a lock it did not take'
  - scripts/stamp-test.sh passes locally, its wait cases recast for the one way, with a case that a run holding the lock is not held back again by budget_run_wait
  - One real deploy on the merged branch, run bare (`mise run deploy deploy-lock shot`), whose console shows the run waited for a quiet target, took the target's lock and ran
  - CI (ci.yml) green on task/deploy-lock
---

# task/deploy-lock

## Purpose
Leave one way of waiting for a quiet host before a measured run: the run takes the lock itself after the wait (`budget_wait_quiet … take`), as the measured suite already does, so deploy's runs on the target stop waiting under the lock deploy's wrapper took for them.

## Scope
In: scripts/bundle-run.sh (the take, for every deploy run), scripts/budget.sh (budget_wait_quiet without the wait-under-the-caller's-lock mode; budget_run_wait), scripts/deploy.sh (`locked` shared only; the run's command line), scripts/stamp-test.sh (the wait cases), the docs of each.
Out: judging bench, ui-screen and shot by load, and the power profile and supply (B-AHDLGENGYCIIONZC); deploy.sh's name read and bundle.sh, which task/build-provenance changes.

## Context & constraints
- task/quiet-before-lock made the measured suite wait without its lock and then take it (`budget_wait_quiet … take`, budget_wait_lock); deploy's runs still ran under `flock -x` that deploy's `locked exclusive` put around bundle-run.sh, and frames.sh and world.sh waited for quiet under it (D-4DCUEZRCVRYPM5K4).
- bundle-run.sh runs only on the target, started by deploy, which tells it the lock as MORK_MEASURE_LOCK; so it is the one place every deploy run passes, including those that wait for nothing today (bench, shot, client-test, doll-close, pitch), which must keep holding the lock exclusively.
- The take holds the lock on descriptor 9 of bundle-run.sh's shell; the script it starts inherits it, so budget_lock_held finds it and budget_measured holds for the run's verdict (L-5CWRKZQTHFB66LWP).
- An exclusive flock waits behind shared ones asked for after it (L-FXIA5XY2XRURSIEF); deploy's shipping and log fetches hold the target's lock shared, and budget_wait_lock bounds the wait.
- The reference machine runs the powersave governor (D-I3IQ65MTM54VNXKW), so a run that waits there is not void on its governor.

### Origin
Promoted from backlog: B-TEIZW36Y6DWYEOAT Deploy's runs take the target's lock through budget_wait_quiet

### Why
quiet-before-lock moved the measured suite's wait for quiet out from under its lock, and the suite takes the lock itself. Deploy's runs still wait under a lock the caller took (deploy's `locked exclusive` wrapper and budget_wait_quiet's wait-under-the-caller's-lock mode), so two ways of waiting remain: deploy's runs should take the target's lock themselves with `budget_wait_quiet … take`, after which that mode and the wrapper go (D-4DCUEZRCVRYPM5K4).

### Notes


## Next
Make the change in budget.sh, bundle-run.sh, deploy.sh and stamp-test.sh; run stamp-test.sh; deploy a shot; CI.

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
