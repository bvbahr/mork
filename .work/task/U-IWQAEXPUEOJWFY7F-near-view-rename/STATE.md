---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - The mark is connect-to-near-meshed in client/src/visit.c and scripts/frames.sh, and no code, comment, test name or string outside dated history says 'near view' or 'far view'
  - CI (ci.yml dispatch) green on the branch
---

# task/near-view-rename

## Purpose
Make the code follow D-WBK5FRXWG7ZVCJJW's call of 2026-12-09: the part of the view distance meshed voxel by voxel is "the near part of the view distance", against "the whole view distance", and the bench mark that times it is `connect-to-near-meshed`.

## Scope
In: the mark in client/src/visit.c (`report_mark("connect-to-near-meshed", …)`) and its line in scripts/frames.sh (`frames_reported`); the comment on `connect_ns` in client/src/visit.h; the test core/src/replica.rs#the_near_part_of_the_view_distance_is_meshed_voxel_by_voxel; the wait `stand_until("the near part of the view distance", …)` in server/tests/world.rs#the_client_view_distance_walked_in_a_straight_line_holds_the_budgets.
Out: the identifiers near_chunks, near_resident, near_meshed and `visit->near_meshed`, which the call keeps; dated history (Logs, Evidence, review reports), which keeps the words it was written with.

## Context & constraints
A case-insensitive rg of the whole tree (`.work` and `.github` named explicitly, since rg skips dot directories) for "near view", "far view" and their `-`/`_` forms found the four places above and nothing else in code, tests, scripts, content or docs; "far view" was already gone from code and the records.

### Origin
Promoted from backlog: B-3VBG523NB37VQMDO Rename the near view: the mark becomes connect-to-near-meshed, and the code says "the near part of the view distance"

### Why
"The near view" (the part of the view distance meshed voxel by voxel) and the bench mark `connect-to-near-view` keep "view", which the owner's calls of 2026-12-08 kept for the C API's borrowed snapshot and the UI's view model, and its counterpart "far view" is a fourth use. The owner called the rename (D-WBK5FRXWG7ZVCJJW); until the code follows, agents copy the old names.

### Notes
Found by task/naming-calls (U-VRQ5WAI6APVLYGPS). Owner, 2026-12-09 (drive-calls/2026-12-09-backlog-curation, near-view): rename. The mark becomes connect-to-near-meshed, prose says "the near part of the view distance", and "far view" becomes "the whole view distance". The identifiers near_chunks, near_resident and near_meshed stay, as does the client's `visit->near_meshed`. The mark's series breaks: no decision, learning, budget or unit cites a connect-to-near-view figure, and frames.sh only checks that the line is printed. The records' "far view" was fixed with the call; what was left is code and tests, listed under Scope.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 70608ab: the rename. After it, `rg -n -i 'near[ _-]view|far[ _-]view' . .work .claude .github` hits only dated history (the project's Log, the overarching reviews of 2026-12-08b and 2026-12-09), D-WBK5FRXWG7ZVCJJW's own record of the call, and this unit's documents, which name the old words to retire them; `connect-to-near-meshed` is in client/src/visit.c and scripts/frames.sh.
- CI run 48196147214 (ci.yml on 70608ab): linux (check, test, scenarios with frames.sh's mark check) and windows green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: no performance surface: a renamed mark, test, wait label and comment; the mark times the same moment. The mark's series breaks at this commit, and no decision, learning, budget or unit cites a connect-to-near-view figure.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 renamed the mark to connect-to-near-meshed and the test, wait and comment to the near part of the view distance
- 2026-12-09 CI green on 70608ab (run 48196147214)
- 2026-12-09 phase execute → finalize
