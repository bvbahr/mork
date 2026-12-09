---
created: 2026-12-04
---

# B-AHDLGENGYCIIONZC Refuse a measurement taken on a loaded host

## Why
Frame runs that measure (scripts/budget.sh#budget_run_measures) and world.sh are now void on load, an unverified stamp and a measured run's governor (slice/limits' trial instruments), but bench and shot are not judged on the load during the run (ui-screen is, as a frame run is), and no run is judged on the power profile and supply it started with, so such a run taken under load or on battery still passes as evidence for a budget. Every unit judges its performance on the reference machine's numbers (D-N7G7P7MV55V2NHX2); rob1's loaded runs showed the cost (L-KJ3JEKDUXOPNVGSC).

## Notes
perf. The reshape's rob1 runs at load 13 read a tick p99 nine times the quiet run's. The suite now judges its own measured run by the others' share of the CPU (scripts/budget.sh#budget_judge, stamp.sh share; suite-stamp), and frame runs, ui-screen (frames_verdict) and world.sh now do the same, but bench and shot are not. Judge those two as the others are; the wait for quiet belongs in the run on the target, before it takes MORK_DEPLOY_LOCK.
- From task/reference-machine: once deploy's runs are judged by load, the wait for quiet goes on the target (stamp.sh share-over sampled there); deploy.sh's own shell on the build host would sample the wrong machine. Add a budget_power beside budget_powersave: the stamp refuses a profile or supply that changed during a run, but nothing yet voids one that started at performance or on battery (D-I3IQ65MTM54VNXKW: balanced, on AC). Plasma's power daemon can switch the profile by itself.
- The wait for quiet on the target before the run takes MORK_DEPLOY_LOCK is done for every measurement (task/deploy-lock, scripts/bundle-run.sh): bench, ui-screen and shot now wait and are void before they start on a governor other than powersave or a target not quiet in time. Left: judging bench and shot by the load during the run (ui-screen already is, through frames_verdict), and budget_power for the starting profile and supply.
- "bench and shot" means a shot on a display; a software shot measures nothing since task/shot-display (budget_run_measures), so it is neither waited for nor judged
