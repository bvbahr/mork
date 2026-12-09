---
created: 2026-12-04
---

# B-AHDLGENGYCIIONZC Refuse a measurement taken on a loaded host

## Why
Deploy's runs on the reference machine are not judged by load, governor or power: the stamp records them and nothing voids a run, so a run taken under load passes as evidence for a budget. Every unit judges its performance on the reference machine's numbers (D-N7G7P7MV55V2NHX2); rob1's loaded runs showed the cost (L-KJ3JEKDUXOPNVGSC).

## Notes
perf. The reshape's rob1 runs at load 13 read a tick p99 nine times the quiet run's. The suite now judges its own measured run by the others' share of the CPU (scripts/budget.sh#budget_judge, stamp.sh share; suite-stamp), but deploy's frame, crowd, dig and bench runs are only stamped, so a loaded one still passes as evidence. Judge every measurement by stamp.sh share, governor and power as budget_judge does the suite's; the wait for quiet belongs in the run on the target, before it takes MORK_DEPLOY_LOCK.
- Related, not merged: B-UCR4M424T5FAWCH3 moves the wait for a quiet host out from under the measurement lock; the runs this item judges would wait the same way.
- From task/reference-machine: once deploy's runs are judged by load, the wait for quiet goes on the target, inside deploy's command line ahead of its flock (stamp.sh share-over sampled there), checked again under the lock; deploy.sh's own shell on the build host would sample the wrong machine. Add a budget_power beside budget_powersave: the stamp refuses a profile or supply that changed during a run, but nothing yet voids one that started at performance or on battery (D-I3IQ65MTM54VNXKW: balanced, on AC). Plasma's power daemon can switch the profile by itself.
