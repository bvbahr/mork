---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'Every deploy run takes the target''s lock exclusively itself in scripts/bundle-run.sh, before its script starts, and the script holds it on the descriptor it inherits. A measurement takes it through budget_wait_quiet given the lock (`budget_run_wait <run> <lock>`): it waits for a quiet target without the lock, takes it, judges the load again under it; a measured frame run or world.sh does not wait a second time (budget_run_wait waits only for an unmeasured run). A run that measures nothing takes it without the wait (budget_lock_exclusive) and is never void'
  - 'One way of waiting is left: budget_wait_quiet has no mode that waits under a lock its caller took (without a lock given a run is unmeasured, holds no lock and is not judged by its governor), and deploy.sh''s `locked` has no exclusive mode; no script waits for quiet under a lock it did not take'
  - scripts/stamp-test.sh passes locally, its wait cases recast for the one way, with a case that a run holding the lock is not held back again by budget_run_wait
  - 'Two real deploys of the branch, run bare: a measurement (`mise run deploy deploy-lock shot`), whose console shows the run waited for a quiet target, took the target''s lock and ran; and a run that measures nothing (`mise run deploy deploy-lock client-test`), which took the lock without the wait and was not void'
  - CI (ci.yml) green on task/deploy-lock
---

# task/deploy-lock

## Purpose
Leave one way of waiting for a quiet host before a measured run: the run takes the lock itself after the wait (budget_wait_quiet given the lock), as the measured suite already does, so deploy's runs on the target stop waiting under the lock deploy's wrapper took for them.

## Scope
In: scripts/bundle-run.sh (the take, for every deploy run), scripts/budget.sh (budget_wait_quiet without the wait-under-the-caller's-lock mode; budget_run_wait; budget_lock_exclusive), scripts/deploy.sh (`locked` shared only; the run's command line), scripts/test.sh (its call), scripts/stamp-test.sh (the wait cases), the docs of each: mise.toml's TEST_QUIET_WAIT_SECONDS note, AGENTS.md's reference-machine bullet.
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
- budget_run_wait without a lock lets a run that already holds MORK_MEASURE_LOCK exclusively go on at once: it holds the lock as bundle-run.sh gave it, after its wait. Refusing a caller's own hold instead, as test.sh does, cannot tell that hold from bundle-run.sh's without a further mechanism, so the comment says what the skip trusts. Any other run waits without a lock and is unmeasured, whatever lock its caller holds.
- Every deploy measurement now waits for a quiet target before it starts, bench, ui-screen and shot too, which waited for nothing under the old `flock -x`; judging them by load stays B-AHDLGENGYCIIONZC's. A run that measures nothing (client-test, doll-close, pitch) takes the lock exclusively as it did under `flock -x`, without the wait, and is never void: void is a measured run's verdict (D-4DCUEZRCVRYPM5K4), and holding the lock shared would let ports and the display clash and let shared holders pass a waiting exclusive request (L-FXIA5XY2XRURSIEF). The wait is the half of B-AHDLGENGYCIIONZC's note that put the wait for quiet in the run on the target, before it takes MORK_DEPLOY_LOCK.

## Next
All five criteria have evidence after the review's fixes; ready for the lead to integrate and finalize.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- scripts/stamp-test.sh passes locally (exit 0), shellcheck -x clean on the changed scripts; with budget_run_wait's skip removed, the new case fails: 'a run that measures under the lock it took exited 3, not 0'
- CI 48238824626 on 4bdb1512 (the code; later commits touch only this STATE.md): green, linux and windows, stamp-test.sh among the Test step
- Deploy tries before the review: the first stopped at 'build: the checkout changed while it was built' (a STATE.md edit mid-build); the second, at 4abe41ad, failed in the build on rob1: 'No space left on device' (/ 100 %, 64M free; scratch/mork/build holds ~70G of other worktrees' builds). rob1 then freed by the lead
- Before the review's fixes: mise run deploy deploy-lock shot, bare, at 0fe0cdab (changes clean), exit 0 in 46 s on britkab2 (powersave, on AC). Its console: 'other processes used 0.0 % of the machine's CPU over the 10 s under /home/agent1/mork-measure.lock before the run started, after it waited 10 s for a quiet host; a run counts with at most 7 %'; stamp others 0.3 % during the run; visit-result OK; shot at /home/agent1/mork-runs/deploy-lock-0fe0cdab75-shot/out/shots/visit.png. Before it, the build directory, new after the cleanup of rob1, had no unpacked assets (bundle refused); they were unpacked with the suite's own step (mork-assets unpack) under flock -s of rob1.lock
- Review fixes (M1, S3, S4, N1, N2): scripts/stamp-test.sh passes locally (exit 0) with the new case that budget_lock_exclusive starts holding the lock exclusively on cpus-performance with a limit of -1; with its flock skipped the case fails ('a run that measures nothing did not start holding the lock exclusively'); shellcheck -x --source-path=SCRIPTDIR clean on the changed scripts
- Criterion 4, measurement: mise run deploy deploy-lock shot, bare, at 2daf909a (changes clean), exit 0 on britkab2 (governor powersave). Console: 'other processes used 0.0 % of the machine's CPU over the 10 s under /home/agent1/mork-measure.lock before the run started, after it waited 10 s for a quiet host; a run counts with at most 7 %'; stamp others 0.4 % during the run; visit-result OK; shot at /home/agent1/mork-runs/deploy-lock-2daf909ae7-shot/out/shots/visit.png; logs scratch/mork/build/24eaee0a6630/deploy/deploy-lock-2daf909ae7/shot
- Criterion 4, run that measures nothing: mise run deploy deploy-lock client-test, bare, at 2daf909a, exit 1 in 16 s from start to logs back. Its console has no wait line and no void line: it took the lock without the wait and was not void (exit 1, not 3). It failed at its test step as the review foresaw: 'a client with another digest ended with status 127, not 1' (client-other-digest not in the bundle, B-CO3G5EVODVMMYTOJ); logs scratch/mork/build/24eaee0a6630/deploy/deploy-lock-2daf909ae7/client-test
- CI 48240828745 on 2daf909a (the review's fixes): green, linux (Check, Test with stamp-test.sh) and windows

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-4DCUEZRCVRYPM5K4: replace "Deploy's runs still wait under their caller's lock (B-TEIZW36Y6DWYEOAT)." with "A deploy's measurement on the target waits the same way: bundle-run.sh waits for a quiet target without the target's lock and then takes it (budget_run_wait given the lock); a run there that measures nothing takes the lock exclusively without the wait and is never void." Add scripts/bundle-run.sh to refs.
- [x] decision: D-I3IQ65MTM54VNXKW: the bullet "bench, ui-screen and shot are only stamped" becomes "…bench, ui-screen and shot wait for a quiet target and are void when it is not quiet in time or not on powersave before they start (bundle-run.sh), but are not judged on the load during the run, and the starting power profile and supply are not judged (B-AHDLGENGYCIIONZC)."
- [x] decision: the limits slice's DESIGN.md (lead edits on main): :228-231 becomes "For a rung run there to know it is measured (C3), deploy passes the target's lock path as MORK_MEASURE_LOCK; bundle-run.sh waits for a quiet target, takes the lock exclusively on a descriptor the run inherits, and budget_lock_held finds it in fdinfo (L-5CWRKZQTHFB66LWP)."; :224 "the run holds the target's lock exclusively for the whole trial"; at :275 the consequence that a trial of several rung runs under one bundle-run waits once, so a burst between rungs voids the rung instead of costing a wait.
- [x] backlog: note on B-AHDLGENGYCIIONZC: "The wait for quiet on the target before the run takes MORK_DEPLOY_LOCK is done for every measurement (task/deploy-lock, scripts/bundle-run.sh): bench, ui-screen and shot now wait and are void before they start on a governor other than powersave or a target not quiet in time. Left: judging those three by the load during the run, and budget_power for the starting profile and supply." Also strike "the way B-TEIZW36Y6DWYEOAT has deploy's runs take the lock" from its note.
- [x] backlog: doll-close is evidence, not a measurement (bundle-run.sh), yet frames_run on a real display judges it void by load (frames.sh#frames_verdict): frames_run takes whether the run measures from its caller, so evidence runs are neither waited for nor judged.
- [x] perf: no runtime surface. A deploy's measurement spends at least two of budget_quiet_sample's 10 s samples before it starts (one without the lock, one under it): 10 s more than frame runs on a real display and world.sh spent, 20 s more for bench, ui-screen, shot and software frame runs, which did not wait; on a busy target up to TEST_QUIET_WAIT_SECONDS. Runs that measure nothing wait only for the lock.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 phase execute → finalize
