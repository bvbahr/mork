---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - every confirmed record and doc fix of overarching review 9, as the Fable check corrected it, is applied
  - the report sits beside the shared-world milestone with the findings, the verification and an Applied section
  - dev-proc check is clean of new problems
---

# task/review-9-fixes

## Purpose
Apply the record and doc fixes of overarching review 9, as Fable's verification corrected them, and file its report beside the shared-world milestone.

## Scope
In: items 1 (the facts only), 2 to 8, 10 and 11: decisions, learnings, backlog, PILLARS.md and the limits slice's DESIGN.md and STATE.md (the lead's authorisation); the report.
Out: code; D-RD4M4XKIL3AKTVZI's importance and the first view trial's scope (owner calls 9 and 1).

## Context & constraints
The verification's fix texts win over the findings' own. Records keep dev-proc's formats and hold only why plus cues; superseded records are deleted, their history in git.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The lead reviews and merges; calls 1 and 9 go on the owner's sheet.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Fixes applied: items 7 (e2e436c), 3 (3bcb49b), 4 (a298a89), 5 and 6 (b056004), 8 (15a95af), 10 and 11 (8854577), 1 and 2 (13b509b); item 9 left to the owner; the Applied section of the report says what changed where.
- Report: .work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-09d.md, each finding with its verdict, then Applied and For the owner.
- dev-proc check: no new problems (the one warning, slice/limits' Next, predates this unit).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: size the worker queues apart from MAX_SLOTS, so the view distance can grow past 128 m (the content and server caps; this depends on owner call 1)

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 review 9's fixes applied (items 1 to 8, 10, 11); report review-overarching-2026-12-09d.md; calls 1 and 9 for the owner
- 2026-12-09 phase execute → finalize
