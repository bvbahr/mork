---
created: 2026-12-04
---

# B-AHDLGENGYCIIONZC Refuse a measurement that started on another power profile or supply

## Why
Every run that measures (scripts/budget.sh#budget_run_measures) is void on load, an unverified stamp and a measured run's governor, through budget.sh's gate (budget_run_wait, budget_run_verdict), but no run is judged on the power profile and supply it started with, so one taken at performance or on battery still passes as evidence for a budget. Every unit judges its performance on the reference machine's numbers (D-N7G7P7MV55V2NHX2); rob1's loaded runs showed the cost (L-KJ3JEKDUXOPNVGSC).

## Notes
perf. The reshape's rob1 runs at load 13 read a tick p99 nine times the quiet run's. The suite now judges its own measured run by the others' share of the CPU (tools/harness/src/verdict.rs#judge, stamp.rs `share`; suite-stamp), and every run that measures now does the same through budget.sh's gate (task/measure-gate); the wait for quiet belongs in the run on the target, before it takes MORK_DEPLOY_LOCK.
- From task/reference-machine: once deploy's runs are judged by load, the wait for quiet goes on the target (the harness's share over a sample (stamp.rs `share_over`) sampled there); deploy.sh's own shell on the build host would sample the wrong machine. Add a power rule beside the harness's powersave rule (verdict.rs `powersave`): the stamp refuses a profile or supply that changed during a run, but nothing yet voids one that started at performance or on battery (britkab2 was to run balanced, on AC, under the deleted D-I3IQ65MTM54VNXKW; no profile is required of rob1 yet, D-V5L3RY3OGNJDL3DT). Plasma's power daemon can switch the profile by itself.
- The wait for quiet on the target before the run takes MORK_DEPLOY_LOCK is done for every measurement (task/deploy-lock, scripts/bundle-run.sh): bench, ui-screen and shot now wait and are void before they start on a governor other than powersave or a target not quiet in time. bench and a shot on a display are judged on the load during the run through budget.sh's gate (budget_run_verdict; task/measure-gate). Left: the power rule for the starting profile and supply.
- "bench and shot" means a shot on a display; a software shot measures nothing since task/shot-display (budget_run_measures), so it is neither waited for nor judged
- Absorbed by harness step 2 (B-TFJJWMMNKLCORSTS): the starting profile and supply become one call to the harness's verdict (task/harness-language).
