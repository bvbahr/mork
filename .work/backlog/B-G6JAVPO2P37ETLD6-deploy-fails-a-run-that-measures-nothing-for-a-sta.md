---
created: 2026-12-09
priority: '3'
---

# B-G6JAVPO2P37ETLD6 Deploy fails a run that measures nothing for a stamp the machine refused

## Why
deploy.sh fails a run whose logs hold no complete stamp when its name is one of bundle-run.sh's measurements, but whether a run measures is budget_run_measures' answer: a frame run drawn in software measures nothing, and frames.sh lets it pass with a stamp refused for a governor or power line that changed, which deploy then turns from exit 0 into 1 (D-I3IQ65MTM54VNXKW: software frame runs are not judged).

## Notes
- From overarching review 16. deploy's own shell cannot ask budget_run_measures: MORK_DISPLAY and MORK_SOFTWARE_RENDER reach the run through MORK_DEPLOY_ENV, so the answer is the target's (bundle-run.sh already asks it for the lock) and comes back with the logs. Logs that did not come back still fail.
- stamp-test.sh: the same refused stamp fails a measurement's deploy and not a software run's.
- After task/shot-display a software shot measures nothing too, but play.sh ends its stamp with stamp.sh end directly, so a refused stamp fails the shot itself: end it as frames.sh does (budget_stamp_end) in the same change.
- Update deploy.sh's header, stamp.sh's and bundle-run.sh's, which say deploy verifies a measurement's stamp.
