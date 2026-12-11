---
created: 2026-12-11
---

# B-NNFFWHQAEXZUY52L perf: read review 39's 6 s suite rise by step

## Why
Review 39's counted suite run (1b5fd1c1) took 136 s of its 151 s budget, 6 s over review 38's at 3a8cfb16 (130 s), and the earlier counted runs kept totals only, so no step compares (review-overarching-2026-12-11e, finding 5). Known growth in the range is the walk scenario's flight phase (+3.0 s) and measure-test.sh's size-trend block (the glue step 8 s); terrain-cull has since closed and ts-content's design adds to the suite next.

## Notes
- Take one `mise run suite-measure 3a8cfb16` and file its step lines beside review 38's counted run, compared with the step table in review-overarching-2026-12-11e-suite-measured.md.
- If the glue step or the Rust step carries the rise, the owning unit gets a note. No budget change is proposed.
- Counted runs since: 166 s at 4248e14e (review 40), 139 s at ccf5885f (task/review-40-fixes) and 135 s at a2e5d67d (review 41), each step table beside its report or task (the task's in `dp dig U-DDQ2TNCHPYB3JFUE`). Read 3a8cfb16's steps against them.
