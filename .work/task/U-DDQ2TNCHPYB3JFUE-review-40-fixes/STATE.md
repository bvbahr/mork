---
phase: finalize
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
- finding 1: window ui's devtools phases cheaper, keeping what they prove; the granted phase rides `trusted`'s visit, and the denied phase `forget`'s, on the `changed` server run with the `devtools-denied` set (the lead's call, within the 151 s budget); a counted `mise run suite-measure` of each step, its step lines beside this task (`suite-measured.md`)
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
The criteria hold; the lead reviews and merges, then finalize harvests the Harvest.

## Evidence
- Finding 1, on the build host (unmeasured, loaded): window ui's phases timed from their ok lines; before, `trusted` 6.5 s, `forget` 6.6, the granted devtools phase 6.4, the denied 6.5; after, `trusted` with the granted key steps 6.7 s, the denied phase 8.9 (the host's load). The granted phase's assertions (panel opened, flight asked and granted on then off in order, panel closed, its four key shots) are unchanged, read from `trusted`'s log and shots.
- The owner's budget call sits on drive-calls/2026-12-11-review-40 (the lead's sheet); the budget is unchanged here.
- Finding 1, counted, the granted ride alone (`suite-measured.md`, beside this file): `mise run suite-measure cefe2d48` took 154 s of 151, counted (2.1 % other CPU, powersave), exit 1; window ui 43 s against review 40's 56 and review 39's 30, every other step within a second of review 40's; the denied phase's own visit was the 13 s left.
- Criterion 1, counted, both rides (`suite-measured.md`): `mise run suite-measure ccf5885f` took 139 s of 151, counted (2.9 % other CPU, powersave), exit 0; window ui 29 s, back at review 39's 30 with both devtools phases in it, every other step within a second of the first run's.
- The denied phase needs no server of its own: the `changed` server's clients that refuse its key never reach its content, so it runs the `devtools-denied` set, and `forget`'s visit, which trusts it afresh and joins, takes the denied key steps (devtools key, Down, Space, Escape) with all four assertions and three key shots unchanged (the lead took it as within policy, as it keeps the phase's coverage and the budget). On the build host, `window-ui.sh` run alone (loaded, timed from its ok lines) passed in about 24 s, against 29 s for the same script run alone with the granted ride only.
- Check and suite on the build host at ccf5885f: `env -u MORK_OUT mise run check` passed (23 s of 60); `mise run test` passed (855 Rust tests run, 855 passed, 8 skipped; unit-test 1461 checks, ui-test 600, 0 failed; 97 s of 151 s, unmeasured; its window ui step 17 s on the build host). `dp check` ok. (At c1a6f82c, the granted ride alone, both had passed too: check 43 s, the suite 99 s.)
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
- [x] perf (in the closing commit): done, measured: the devtools phases riding trusted's and forget's visits took window ui from 56 to 29 s on the measuring host and the suite from 166 to 139 s of 151 (the granted ride alone, 154 s); not done, nothing
- [x] learning (L-U66MKZ6KWRNXYS3O): a window ui visit's cost is its server start, client start, join and world shot (about 6.5 s on the build host, 13 on the measuring host); key steps in an existing visit cost well under a second, so an in-world check rides a visit already in the world
- [x] process (owner call on drive-calls/2026-12-11-review-40; B-UMIDDKZ5WYETJXU3): a unit that adds a drawn suite step or phase took no counted run before merging, so the 26 s rise was found at the overarching review (review 40, finding 2 and owner call 2)

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 counted suite-measure of cefe2d48: 154 s of 151, window ui 43 s (was 56); held for the owner's budget call
- 2026-12-11 denied phase rides forget's visit (ccf5885f), the lead's call; counted suite-measure of ccf5885f: 139 s of 151, window ui 29 s
- 2026-12-11 pi review of the branch: 0 Must, 2 Should, 7 Nit; all taken
- 2026-12-11 merged to main (branch CI 48836724701; check and the suite at the merge, 87 s of 151)
- 2026-12-11 phase execute → finalize
