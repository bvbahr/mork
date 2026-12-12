---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - The cause of mork-server::world viewer's slow, variable time on the CI linux runner (whole test 14.5-22.1 s against its 19.8 s target; join 16.9 and 18.3 s in the two misses) is established from logs or a local reproduction
  - The viewer test fits its target on CI by a fix to the cause, or a split of the join into a sibling test; the target is not moved without the owner
  - mise run check and the measured suite pass; two consecutive CI linux runs meet suite-targets
---

# task/viewer-join

## Purpose
Keep the full viewer scenario within its CI target without weakening the test.

## Scope
In: contention during the suite's viewer join.
Out: changing coverage, the measured world scenario, targets or budgets.

## Context & constraints
Keep nextest's world group serial and retain the overlap of tick waits that made six suite slots pay (L-UFLJ4CIJEFEELKTO).


## Next
Independent review and integration by the lead.

## Evidence
- Linux `junit-linux` artifacts of 49005578055 and 49008170700: viewer started 0.013 and 0.000 s after crowd ended. Viewer took 20.795 and 22.143 s; `Viewer::join` took 16.9 and 18.3 s (through every chunk held 13.20 and 13.72 s, then meshing 3.74 and 4.59 s). `open` polls every millisecond; the first chunk was held within 0.7 s in each. The two workers used 18.63 and 18.40 CPU seconds, including about 12.6 s meshing (14,157 jobs averaging 891 and 890 µs); no orphan or re-fetch. The same work took much longer than two uninterrupted workers would need. Both joins ran beside content sets (including two runs at once), core source checks and first-person tests in the five other slots, not beside crowd.
- Build host under outside load (53–90 on 16 cores): `mise run check` completed analyses but exceeded 60 s (164, 112 s); first `mise run test` hit its 15 min build guard, second passed 941 Rust tests, 10 skipped, then failed at window ui (trust timeout). The local junit shows the viewer started with just one other test still running. A further check took 63 s and the suite passed unjudged in 168 s. Once load eased, `mise run check` passed in 22 s, then `mise run test` passed in 106 s unjudged (Rust 42 s, 941 passed, 10 skipped; viewer 8.4 s, crowd 26.8 s).
- `mise run suite-measure 4e61856c` passed in 139 of 151 s (exclusive, powersave, others 2.4 %). Rust 58 s, viewer 13.8 s, crowd 37.2 s.
- Consecutive dispatches on 4e61856c: linux, windows and windows-run all passed. CI 49012651767: viewer 9.7 of 19.8 s (join 6.4), crowd 35.6 of 42 s, Rust 51 s. CI 49014124171: viewer 12.2 of 19.8 s (join 8.4), crowd 40.5 of 42 s, Rust 63 s. Each viewer started beside just one remaining test, 5.7 and 10.0 s after crowd ended. Each still meshed 14,157 chunks. Worker CPU seconds per second of join rose from 1.10 and 1.00 to 1.86 and 1.83 of two available, consistent with removing contention. Worker CPU time itself also varied (11.92 and 15.36 s), so the entire wall gain cannot be attributed to scheduling.

## Harvest
- [x] perf: limited competition with the viewer's workers in the suite alone. Starting viewer later costs overlap, but the counted suite and both CI runs fit; no target or game change, no game performance claim or outstanding performance gap.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 traced the two failed joins in CI's junit; weighted viewer alone in the suite profile, leaving room for one neighbouring test. No test body or target changed.
- 2026-12-12 verified 4e61856c locally, on the measuring host and in two consecutive green CI runs.
- 2026-12-12 reviewed (astra: merge; two nits, the criterion's figures corrected)
- 2026-12-12 phase execute → finalize
