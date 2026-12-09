---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'Every deploy run takes the target''s lock itself, before its script starts, through budget_wait_quiet given the lock (`budget_run_wait <run> <lock>` in scripts/bundle-run.sh): it waits for a quiet target without the lock, takes it exclusively, judges the load again under it, and the script it starts holds it on the descriptor it inherits; a measured frame run or world.sh does not wait a second time (budget_run_wait waits only for an unmeasured run)'
  - 'One way of waiting is left: budget_wait_quiet has no mode that waits under a lock its caller took (without take a run is unmeasured, holds no lock and is not judged by its governor), and deploy.sh''s `locked` has no exclusive mode; no script waits for quiet under a lock it did not take'
  - scripts/stamp-test.sh passes locally, its wait cases recast for the one way, with a case that a run holding the lock is not held back again by budget_run_wait
  - One real deploy on the merged branch, run bare (`mise run deploy deploy-lock shot`), whose console shows the run waited for a quiet target, took the target's lock and ran
  - CI (ci.yml) green on task/deploy-lock
---

# task/deploy-lock

## Purpose
Leave one way of waiting for a quiet host before a measured run: the run takes the lock itself after the wait (`budget_wait_quiet … take`), as the measured suite already does, so deploy's runs on the target stop waiting under the lock deploy's wrapper took for them.

## Scope
In: scripts/bundle-run.sh (the take, for every deploy run), scripts/budget.sh (budget_wait_quiet without the wait-under-the-caller's-lock mode; budget_run_wait), scripts/deploy.sh (`locked` shared only; the run's command line), scripts/test.sh (its call), scripts/stamp-test.sh (the wait cases), the docs of each: mise.toml's TEST_QUIET_WAIT_SECONDS note, AGENTS.md's reference-machine bullet.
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
- With the wait under a caller's lock gone, budget_wait_quiet's `take` word said nothing the lock argument did not: a lock given is a lock taken. So the lock is now its optional fourth argument and `take` is gone (test.sh's call follows); budget_run_wait takes the same optional lock, which bundle-run.sh passes.
- budget_run_wait without a lock lets a run that already holds MORK_MEASURE_LOCK exclusively go on at once: it took the lock after its wait (bundle-run.sh). Any other run waits without a lock and is unmeasured, whatever lock its caller holds.
- Every deploy run now waits for a quiet target before it starts, bench, shot, client-test, doll-close and pitch too, which waited for nothing under the old `flock -x`; judging bench, ui-screen and shot by load stays B-AHDLGENGYCIIONZC's. The wait is the half of B-AHDLGENGYCIIONZC's note that put the wait for quiet in the run on the target, before it takes MORK_DEPLOY_LOCK.

## Next
All five criteria have evidence; await the lead's Fable review fixes, then finalize.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- scripts/stamp-test.sh passes locally (exit 0), shellcheck -x clean on the changed scripts; with budget_run_wait's skip removed, the new case fails: 'a run that measures under the lock it took exited 3, not 0'
- Real deploy not yet done: two tries of mise run deploy deploy-lock shot (bare) stopped in deploy's build on rob1, before anything reached the target: first 'build: the checkout changed while it was built' (a STATE.md edit of mine mid-build), then 'No space left on device' building mork-capi (rob1's / at 100 %, 64 MB free; scratch/mork/build holds ~70 GB of worktrees' builds). Needs the lead to free space.
- CI 48238824626 on 4bdb1512 (the code; later commits touch only this STATE.md): green, linux and windows, stamp-test.sh among the Test step
- Deploy not yet done: the first try stopped at 'build: the checkout changed while it was built' (a STATE.md edit mid-build); the second, at 4abe41ad, failed in the build on rob1: 'No space left on device' (/ 100 %, 64M free; scratch/mork/build holds ~70G of other worktrees' builds). Criterion 4 waits on space
- Criterion 4 met: mise run deploy deploy-lock shot, bare, at 0fe0cdab (changes clean), exit 0 in 46 s on britkab2 (powersave, on AC). Its console: 'other processes used 0.0 % of the machine's CPU over the 10 s under /home/agent1/mork-measure.lock before the run started, after it waited 10 s for a quiet host; a run counts with at most 7 %'; stamp others 0.3 % during the run; visit-result OK; shot at /home/agent1/mork-runs/deploy-lock-0fe0cdab75-shot/out/shots/visit.png. Before it, the build directory, new after the cleanup of rob1, had no unpacked assets (bundle refused); they were unpacked with the suite's own step (mork-assets unpack) under flock -s of rob1.lock

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: amend D-4DCUEZRCVRYPM5K4's Consequences: replace "Deploy's runs still wait under their caller's lock (B-TEIZW36Y6DWYEOAT)." with "Deploy's runs on the target wait the same way: bundle-run.sh waits for a quiet target without the target's lock and then takes it (budget_run_wait given the lock), for every run, those that measure nothing too." Add scripts/bundle-run.sh to its refs, and drop `[take]`/`take` wording wherever a record cites budget_wait_quiet: a lock given is a lock taken.
- [ ] backlog: note on B-AHDLGENGYCIIONZC: the wait for quiet on the target before it takes MORK_DEPLOY_LOCK is done (task/deploy-lock, scripts/bundle-run.sh), for every deploy run; what is left is judging bench, ui-screen and shot by load, and budget_power for the starting profile and supply.
- [ ] perf: no runtime surface. Every deploy run now spends at least two of budget_quiet_sample's 10 s samples (one without the lock, one under it) before it starts, client-test, doll-close and pitch included, which waited for nothing before; on a busy target it waits up to TEST_QUIET_WAIT_SECONDS. No gap left.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
