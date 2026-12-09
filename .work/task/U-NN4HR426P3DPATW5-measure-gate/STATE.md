---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - budget.sh holds the one gate that asks budget_run_measures before a run waits for a quiet host (budget_run_wait) and before it is judged void (budget_run_verdict); frames.sh, ui-screen.sh, world.sh, play.sh's shot, bench.sh and bundle-run.sh go through it, and no script calls the wait or the verdict on its own say (frames_wait and frames_verdict are gone)
  - stamp-test.sh shows a run reclassified in a stand-in bundle-run.sh's measurements list change both its lock path (a wait that can void it, against the lock taken without one) and its verdict (void on a loaded stamp, against not judged)
  - bench and a shot on a display wait for a quiet host and are void (exit 3) by the same rules as world; play.sh ends its stamp through budget_stamp_end, so a software shot whose stamp the machine refused passes, while a shot on a display with that stamp is void
  - deploy.sh verifies a run's stamps only when the target said, in the logs it brought back, that the run measures (bundle-run.sh writes budget_run_measures' answer into run/); logs that did not come back still fail, and so do logs that say nothing, as a measurement's; stamp-test.sh shows the same refused stamp fail a measurement's logs and pass a software shot's
  - the headers of deploy.sh, stamp.sh, bundle-run.sh, world.sh, bench.sh, play.sh, frames.sh and budget.sh say the gate as it is
  - stamp-test.sh passes locally with negative controls, shellcheck as check.sh runs it is clean, a deploy of bench to the reference machine passes, and CI (linux, windows) is green on the branch
---

# task/measure-gate

## Purpose
Whether a run waits for a quiet host, is judged void and has its stamp verified by deploy is budget_run_measures' one answer, asked through one gate in budget.sh by every run, so that a change to bundle-run.sh's lists moves the lock path, the verdict and deploy's check together.

## Scope
In: budget.sh's gate (budget_run_wait and budget_run_verdict asking budget_run_measures themselves, the compositor reason with them), its use by frames.sh, ui-screen.sh, world.sh, play.sh, bench.sh and bundle-run.sh; the target's answer carried back in the logs and read by deploy.sh; play.sh's stamp ended through budget_stamp_end; stamp-test.sh's cases; the scripts' headers.
Out: what counts as a measurement (budget_run_measures' lists, unchanged); budget_power for the starting profile and supply (B-AHDLGENGYCIIONZC); judging bench and a shot void before their client's failure, as frame and world runs are (harvested).

## Context & constraints
This unit does both B-4CGACVPFSUQR2DTH (promoted) and B-G6JAVPO2P37ETLD6 (deleted in the opening commit): one gate decides the wait, the verdict and deploy's check. Started from origin/merge/batch35 (main plus task/shot-display, whose software shot measures nothing). D-I3IQ65MTM54VNXKW, D-4DCUEZRCVRYPM5K4, D-NBONQOCRU2UWE2FN and D-ZPKOLVF6FK4D3ZIK hold the rules; MORK_DISPLAY and MORK_SOFTWARE_RENDER reach a deploy's run only through MORK_DEPLOY_ENV, so only the target can answer whether its run measures.

### Origin
Promoted from backlog: B-4CGACVPFSUQR2DTH world.sh waits and judges without asking whether it measures

### Why
budget_run_measures is the one answer to whether a run waits for a quiet host and is judged void; frames.sh, ui-screen.sh and bundle-run.sh ask it, but world.sh calls budget_run_wait and budget_run_verdict on its own say. They agree while world is one of bundle-run.sh's measurements; a change to that list would leave bundle-run.sh taking the lock without the wait and world.sh still judging the run void.

### Notes
- From overarching review 16. Give the non-drawing runs the gate frames_wait and frames_verdict are, in budget.sh, so that B-AHDLGENGYCIIONZC's verdicts for bench and shot go through it too (after task/shot-display a software shot measures nothing). world.sh's header then says it by budget_run_measures, as frames.sh's does.
- stamp-test.sh: a run reclassified in bundle-run.sh's list changes both the lock path and the verdict.
- B-G6JAVPO2P37ETLD6 (Deploy fails a run that measures nothing for a stamp the machine refused): deploy.sh fails a run whose logs hold no complete stamp when its name is one of bundle-run.sh's measurements, but whether a run measures is budget_run_measures' answer: a frame run drawn in software measures nothing, and frames.sh lets it pass with a stamp refused for a governor or power line that changed, which deploy then turns from exit 0 into 1. The answer is the target's and comes back with the logs; logs that did not come back still fail. play.sh ends its stamp with stamp.sh end directly: end it as frames.sh does (budget_stamp_end). Update deploy.sh's, stamp.sh's and bundle-run.sh's headers. stamp-test.sh: the same refused stamp fails a measurement's deploy and not a software run's.


## Next
Push, CI on the branch, a bench deploy to the reference machine.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- stamp-test.sh passes locally under `flock -s` on rob1.lock (20 s). Negative controls, each a mutation of budget.sh, restored after: a verdict that judges every run fails 13 checks (the software shots, the evidence frame runs, world taken out of the measurements); a wait that waits for every run fails 7 (evidence and software runs, the evidence run's lock path, world taken out of the measurements); logs held to every run's stamps fail the software shot's logs; logs let off when they say nothing fail that case.
- Shellcheck as check.sh runs it (every executable under scripts, mise-tasks and the hooks folder, `-x --source-path=SCRIPTDIR`): clean.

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
- 2026-12-09 the gate in budget.sh: budget_run_wait and budget_run_verdict ask budget_run_measures; frame runs, ui-screen, world, bench and the shot go through it; deploy holds logs by the target's answer (budget_run_tell, budget_logs_hold)
