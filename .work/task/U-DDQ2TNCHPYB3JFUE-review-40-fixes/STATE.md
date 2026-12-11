---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'Finding 1: the suite runs within its 151 s budget on the measuring host, shown by a counted suite-measure run whose step lines are kept beside the task'
  - Findings 3 to 12 carried out as the report's dispositions say, or each left with its reason
  - Check and the suite pass; dev-proc check passes
---

# task/review-40-fixes

## Purpose
Carry out overarching review 40's findings (review-overarching-2026-12-11f.md) that need no owner call

## Scope
In:
- finding 1: window ui's devtools phases cheaper, keeping what they prove; the granted phase rides `trusted`'s visit, the denied phase keeps its own server and client (it needs the `devtools-denied` set), as the lead settled pending the owner's budget call on drive-calls/2026-12-11-review-40; one counted `mise run suite-measure` of the fix, its step lines beside this task (`suite-measured.md`)
- findings 3, 5, 7, 8, 9, 11 and 12 fixed directly in the records and the script's header; findings 4 and 10 as backlog items

Out:
- finding 2 and owner call 1 (the suite's budget, kept at 151 s here): the owner's, on the lead's sheet
- finding 3's note on the limits-set sheet, and finding 9's limits folder name: the lead's
- finding 6: moot, task/pump-live is closed
- finding 12's per-tracer log lines (demo server, note, direction review): the lead's

## Context & constraints
- The suite's 151 s budget on the measuring host is the owner's (D-4DCUEZRCVRYPM5K4); it is not raised here.
- Each in-world window ui visit costs about 6.5 s on the build host (server start, client start, join, the world shot) and the key steps little, so riding an existing visit saves nearly a phase.

## Next
Held for the owner's budget call (drive-calls/2026-12-11-review-40): the counted run of the fix is still 3 s over 151 s, and the rest of window ui's rise is the denied phase's own visit. The lead and the owner choose between dropping the denied phase, raising the budget, and the denied phase riding `forget`'s visit (below), which keeps it.

## Evidence
- Finding 1, on the build host (unmeasured, loaded): window ui's phases timed from their ok lines; before, `trusted` 6.5 s, `forget` 6.6, the granted devtools phase 6.4, the denied 6.5; after, `trusted` with the granted key steps 6.7 s, the denied phase 8.9 (the host's load). The granted phase's assertions (panel opened, flight asked and granted on then off in order, panel closed, its four key shots) are unchanged, read from `trusted`'s log and shots.
- The owner's budget call sits on drive-calls/2026-12-11-review-40 (the lead's sheet); keeping the denied phase is the lead's settlement pending it.
- Finding 1, counted (`suite-measured.md`, beside this file): `mise run suite-measure cefe2d48` took 154 s of 151, counted (2.1 % other CPU, powersave), exit 1; window ui 43 s against review 40's 56 and review 39's 30, every other step within a second of review 40's. Criterion 1 is not met: the denied phase's visit is the 13 s left.
- The denied phase does not need a server of its own: the `changed` server's clients that refuse its key never reach its content, so it can run the `devtools-denied` set, and `forget`'s visit, which trusts it afresh and joins, can take the denied key steps (devtools key, Down, Space, Escape) with all four assertions and three key shots unchanged. Tried on the build host, not committed (the lead's settlement): window ui passed, about 24 s against 29; projected about 141 s on the measuring host.
- Check and suite on the build host at c1a6f82c: `env -u MORK_OUT mise run check` passed (43 s of 60); `mise run test` passed (855 Rust tests run, 855 passed, 8 skipped; unit-test 1461 checks, ui-test 600, 0 failed; 99 s of 151 s, unmeasured; window ui 29 s). `dp check` ok.
- Finding 3: limits' Evidence gains the sector cull note and its Harvest's terrain-upload half cites D-DHZVLWI4XB3733HL.
- Finding 4: B-NRAVTN2I7WM2HZQZ. Finding 10: B-CUJ5HCVDR4HV5HKL.
- Finding 5: the project Log's three lines name roles and drop noclip. Finding 12: cull-judged's line says "(records only, not counted)"; B-LZ2XI47JWYOG5NVT gains the tracer clause.
- Finding 6: moot, task/pump-live is closed (its Log line on the project).
- Finding 7: devtools' DESIGN sentence and PLAN bullets; window-ui.sh's header; the tracer's Harvest learning now names L-NAOHFXKG7EB6FDVD's sentence to write against.
- Finding 8: D-UHPSJ722ZYLIDYK3 names `ControlsContent::validate_keys`.
- Finding 9: the tracer's three dert links by path; B-XWANJNOWSNDY73G7's note.
- Finding 11: B-NN2IDHGQDW4H4W6O's first note, B-NNFFWHQAEXZUY52L's note, D-3HPAQES75JLJC2T7's Context.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: done, measured: the granted devtools phase riding trusted's visit took window ui from 56 to 43 s on the measuring host (suite 166 to 154 s of 151); not done, the denied phase's 13 s, pending the owner's call
- [ ] learning: a window ui visit's cost is its server start, client start, join and world shot (about 6.5 s on the build host, 13 on the measuring host); key steps in an existing visit cost well under a second, so an in-world check rides a visit already in the world
- [ ] process: a unit that adds a drawn suite step or phase took no counted run before merging, so the 26 s rise was found at the overarching review (review 40, finding 2 and owner call 2)

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 counted suite-measure of cefe2d48: 154 s of 151, window ui 43 s (was 56); held for the owner's budget call
