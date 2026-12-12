---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - The cause of mork-server::world viewer's slow, variable join phase on the CI linux runner (14.5-22.1 s, target 19.8 s) is established from logs or a local reproduction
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
Check the suite wall on the measuring host, both targets on two CI runs and retry local verification under less load.

## Evidence
- Linux `junit-linux` artifacts of 49005578055 and 49008170700: viewer started 0.013 and 0.000 s after crowd ended. Viewer took 20.795 and 22.143 s; `Viewer::join` took 16.9 and 18.3 s (through every chunk held 13.20 and 13.72 s, then meshing 3.74 and 4.59 s). `open` polls every millisecond; the first chunk was held within 0.7 s in each. The two workers used 18.63 and 18.40 CPU seconds, including about 12.6 s meshing (14,157 jobs averaging 891 and 890 µs); no orphan or re-fetch. The same work took much longer than two uninterrupted workers would need. Both joins ran beside content sets (including two runs at once), core source checks and first-person tests in the five other slots, not beside crowd.
- Build host under outside load (53–90 on 16 cores): `mise run check` completed analyses but exceeded 60 s (164, 112 s); first `mise run test` hit its 15 min build guard, second passed 941 Rust tests, 10 skipped, then failed at window ui (trust timeout). The local junit shows the viewer started with just one other test still running.

## Harvest
- [ ] perf: limit competition with the viewer's workers in the suite alone, not the game's work. Check the cost in Rust step and whole suite time; no game performance claim.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 traced the two failed joins in CI's junit; weighted viewer alone in the suite profile, leaving room for one neighbouring test. No test body or target changed.
