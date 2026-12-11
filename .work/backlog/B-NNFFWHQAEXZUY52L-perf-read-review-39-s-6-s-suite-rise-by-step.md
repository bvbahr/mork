---
created: 2026-12-11
---

# B-NNFFWHQAEXZUY52L perf: read review 39's 6 s suite rise by step

## Why
Review 39's counted suite run (1b5fd1c1) took 136 s of its 151 s budget, 6 s over review 38's at 3a8cfb16 (130 s), and the earlier counted runs kept totals only, so no step compares (review-overarching-2026-12-11e, finding 5). Known growth in the range is the walk scenario's flight phase (+3.0 s) and measure-test.sh's size-trend block (the glue step 8 s); both open designs, ts-content and terrain-cull, add to the suite next, inside a 15 s margin.

## Notes
- Take one `mise run suite-measure 3a8cfb16` and file its step lines beside review 38's counted run, compared with the step table in review-overarching-2026-12-11e-suite-measured.md.
- If the glue step or the Rust step carries the rise, the owning unit gets a note. No budget change is proposed.
- Review 40's counted run at 4248e14e took 166 s (its finding 1); its step table is beside review 40's report. Read 3a8cfb16's steps against both.
