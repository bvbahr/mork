---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - Findings 1, 2, 3, 5, 6, 7, 8 and 9 are carried out as their dispositions say, each with its evidence in Evidence
  - Finding 4's design half is done (ts-content DESIGN section 3 and its owner calls state the evaluator's static analysis as the sheet now asks)
  - Finding 10 waits on the owner and is left as a needs-owner backlog item
  - dev-proc check, mise run check and the suite pass
---

# task/review-39-fixes

## Purpose
Carry out overarching review 39's findings (review-overarching-2026-12-11e.md) that need no owner call.

## Scope
In: findings 1, 2, 3, 5, 6, 7, 8 and 9 as their dispositions say; finding 4's design half (ts-content's DESIGN.md against the sheet's evaluator-checked question); finding 10 recorded as a backlog item that needs the owner.
Out:
- finding 4's sheet, which the lead keeps;
- task/devtools-tracer beyond its first Harvest item: its client half is being built on a branch;
- slice/limits beyond the two lines finding 7 cites: its Evidence and Next are being edited on a branch;
- renaming scratch folders: a record names a folder as it is on disk.

## Context & constraints
- The review's report and its suite files sit beside the milestone (review-overarching-2026-12-11e*.md).
- Records name hosts only by role: the reference machine, the owner's desktop, the build host.
- No cornerstone is touched.

## Next
Every finding in scope is done; the lead reviews and merges. Left for the lead: D-TKTN's raise to structural (review 39's Ranks).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Finding 1: D-WVI7RZ4E2DOVIKAN records the mode bits (refs protocol.rs#INCARNATIONS, movement.rs#MorkMovementMode) and devtools-tracer's first Harvest item is ticked with it; the flags byte's comment cites it; D-WBK5's verbs deny a mode not admitted, D-TKTN's Consequences carry the mode; the comments at protocol.rs's Input doc and its mode test say what those records hold; B-DB44 notes the four-times-sooner wrap; L-LV4X says the flags byte is full (1+2+5).
- Finding 2: trials.json's first-frame limit is 500000 us; sokol's span is a figure of its own in a part that judges the first frame (Logs::sokol_span, scenarios' drawn, as <part>.sokol-span), the GPU's wake in it when the client starts cold, with tests in logs.rs and scenarios/mod.rs, whose own plan and launch marks hold the 0.5 s budget (mork-harness: 117 passed); D-CBCY's Startup bullet and its measured list say 0.5 s and the figure; B-GFEC's Drawn note follows; B-4PXZ is dropped, nothing of it left.
- Finding 3: D-WCWE's title and Decision say the move is to be: Jsonnet is removed once slice/ts-content lands, and D-4YGM holds until then.
- Finding 4 (design half): ts-content's DESIGN section 3 holds the evaluator to static analysis as recommended (an evaluator typecheck in check, checkJs and strict, @types/node pinned; PILLARS gains JavaScript, tools/fixtures' .mjs a backlog item), section 5's npm packages, Windows CI and Names to update follow, and owner call 7 is the sheet's evaluator-checked question with its alternatives; PLAN's tracer criterion and STATE's Next (seven calls) follow. Call 2 now matches the sheet's timing question (start now).
- Finding 5: B-NNFFWHQAEXZUY52L (perf: read review 39's 6 s suite rise by step). Finding 6: B-DK4T gains the size-trend failure at load 17 and the waitfor remedy; B-3ODH dropped.
- Finding 7: limits STATE's Next (:32) and its owner's-desktop Evidence line (:51) name the owner's desktop's trials in the unit's scratch folder on the build host (`turd1/trials`, as on disk), and the bundle's host as the file host; beam STATE's three lines (:46, :53, :65, on main's copy) name its files in the build host's scratch by the unit, with no host or path; ts-content DESIGN's comparison roots likewise (in 4b2fa717); avatar STATE's two dert links (:53, :59) lose the host's address; B-XWANJNOWSNDY73G7 records the check.
- Finding 8: devtools PLAN's sheet line is ticked; DESIGN's three headings lose their sheet parentheses and each Recommended reads Chosen (the owner, drive-calls/2026-12-11-devtools), debug mode's reach too; DESIGN and PLAN name the playtest set content/sets/playtest.content.ts, written after slice/ts-content's port; PLAN's tasks say each ruling rather than wait on the sheet; STATE's answers line loses its playtest.jsonnet clause. ts-content's call 2 keeps only the port's timing and its section 6 says the set is written after the port (in 4b2fa717).
- Finding 9: avatar's STATE (:58) and PLAN (:7) say the startup gap closed with task/first-frame (content's load its own launch marks, the GPU's wake in no budget, D-CBCY); the dropped B-PYQW's motions-file parse-time note lives on as B-FWUTYJNYDQZABGEG (perf).
- Finding 10: B-LZ2XI47JWYOG5NVT (needs: owner) holds the call and review 39's recommendation, nothing beyond not counting.
- Check and test at d1c7e5c7: dp check ok; env -u MORK_OUT mise run check passed, 22 s of 60 (a first run at load 33 passed every step but took 73 s, over its budget); mise run test passed, 852 Rust tests run, 852 passed, 7 skipped; the suite 85 s of 151, unmeasured on the build host.
- pi's review of the branch (0 Must, 5 Should, 8 Nit) addressed as the lead settled it: sokol's span says the wake is in it when cold (0e0e1fd7); hosts by role in beam, limits and avatar (3e958b90); the nits in the commit after. Check and test then: dp check ok; env -u MORK_OUT mise run check passed, 23 s of 60; mise run test passed, 852 Rust tests run, 852 passed, 7 skipped; the suite 93 s of 151, unmeasured on the build host.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf (in the closing commit): none done: the code change is a harness figure read once a scenarios run and comments; the suite grew by assertions in two existing harness tests, no new test

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 finding 1 done
- 2026-12-11 finding 2 done
- 2026-12-11 finding 3 done
- 2026-12-11 finding 4's design half done, with ts-content's shares of findings 7 and 8
- 2026-12-11 findings 5 and 6 done
- 2026-12-11 finding 7 done, beam's lines skipped
- 2026-12-11 finding 8 done
- 2026-12-11 finding 9 done
- 2026-12-11 finding 10 recorded for the owner
- 2026-12-11 pi's review of the branch: 0 Must, 5 Should, 8 Nit; fixing as the lead settled
- 2026-12-11 pi's review addressed
- 2026-12-11 merged to main (branch CI 48822971365; check and the suite at the merge, 105 s of 151); D-TKTN and D-UHPS raised to structural as the review's Ranks say
- 2026-12-11 phase execute → finalize
