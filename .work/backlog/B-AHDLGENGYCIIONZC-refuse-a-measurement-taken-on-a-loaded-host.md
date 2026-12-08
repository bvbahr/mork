---
created: 2026-12-04
---

# B-AHDLGENGYCIIONZC Refuse a measurement taken on a loaded host

## Why
rob1 also runs other projects' jobs, so a run taken under their load passes as evidence for a budget (L-KJ3JEKDUXOPNVGSC). Every unit judges its performance on rob1 numbers (D-N7G7P7MV55V2NHX2).

## Notes
perf. rob1 also runs other projects' jobs. The reshape's rob1 runs at load 13 read a tick p99 nine times the quiet run's. The suite now judges its own measured run by the others' share of the CPU (scripts/budget.sh#budget_judge, stamp.sh share; suite-stamp), but the frame, crowd, dig and bench runs are only stamped, so a loaded one still passes as evidence. Judge every measurement by stamp.sh share as budget_judge does the suite's.
- Related, not merged: B-UCR4M424T5FAWCH3 moves the wait for a quiet host out from under rob1's lock; the runs this item judges would wait the same way.
