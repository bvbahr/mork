---
created: 2026-12-09
priority: '3'
---

# B-4CGACVPFSUQR2DTH world.sh waits and judges without asking whether it measures

## Why
budget_run_measures is the one answer to whether a run waits for a quiet host and is judged void; frames.sh, ui-screen.sh and bundle-run.sh ask it, but world.sh calls budget_run_wait and budget_run_verdict on its own say. They agree while world is one of bundle-run.sh's measurements; a change to that list would leave bundle-run.sh taking the lock without the wait and world.sh still judging the run void.

## Notes
- From overarching review 16. Give the non-drawing runs the gate frames_wait and frames_verdict are, in budget.sh, so that B-AHDLGENGYCIIONZC's verdicts for bench and shot go through it too (after task/shot-display a software shot measures nothing). world.sh's header then says it by budget_run_measures, as frames.sh's does.
- stamp-test.sh: a run reclassified in bundle-run.sh's list changes both the lock path and the verdict.
