---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'F2: L-VCVFIH5LDN32DY64 is titled for the 192 m queue, gives de308a6e''s figures as the present and 59ddab50''s as what they replaced, and cites L-O4XVKRUNRQACBUCB, not B-F5YAB3CRTBGGMUYX; B-6XLF3BQTXLYEMPEQ carries the 160 m join''s move (B-PHRGSAWCU2PNIIMB); slice/limits'' Next names B-PHRGSAWCU2PNIIMB'
  - 'F3: gate-startup''s merge line in the project Log names its branch CI (48793239372); AGENTS.md''s cadence bullet gives the merge line its count and its CI run id; B-PVB2PFGYLB4736JK dropped'
  - 'F6: B-TFJJWMMNKLCORSTS and B-NDUF6IGMNBTIMFDF cite D-V5L3RY3OGNJDL3DT''s Consequences instead of B-QCG4 and gate-startup; D-ECQHIVSISCPWTPCY names B-NDUF6IGMNBTIMFDF'
  - 'F7: scripts/frames.sh''s header and D-V5L3RY3OGNJDL3DT''s Decision say a window that was short, never opened or closed with the view not whole'
  - 'F8: B-BCBM5NPZW5TPH7GH has a note for VoidUnwhole and void-unwhole, and for seat/player and window/client'
  - 'F9: perf-hud''s Evidence names no absolute path, and its Next holds no Harvest candidate (moved to Harvest as backlog (perf))'
  - 'F10: slice/limits'' Evidence has one line for view-unwhole and one for bundle-cost, with their decisions and backlog ids'
  - dev-proc check and mise run check pass; mise run test passes (frames.sh changed)
---

# task/review-38-fixes

## Purpose
Fix the record and doc findings of overarching review 38 (review-overarching-2026-12-11d.md beside the milestone) as disposed, so the records state the present.

## Scope
In: findings 2, 3 (the run id and B-PVB2PFGYLB4736JK), 6, 7, 8, 9 and 10, as the report disposes them.
Out: finding 1 (size-trend's branch), finding 4 (the counted run, filed as review-overarching-2026-12-11d-suite-measured.md), finding 5 (slice/devtools, on main), and the records-only exemption of finding 3 (owner call 1, on the owner's sheet).

## Context & constraints
- A review-fix merge: not counted toward the three (AGENTS.md cadence).
- The report was written at 3a8cfb16; each cited line is checked against main at 4b907ccd before it is changed.
- Superseded text is replaced, not appended beside (PILLARS, Zero drift).

## Next
The lead merges the branch (a review-fix merge, not counted), then finalize and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- F2: L-VCVF's title, Observation and Why give de308a6e's queue as the present, 59ddab50's as replaced, and cite L-O4XV; B-6XLF's Why is past and its note gives the move; limits' Next names B-PHRG (37a02892)
- F3: gate-startup's merge line names CI 48793239372 (its branch CI at 96b0b31d, success); AGENTS.md's cadence bullet gives the merge line's form with its count and CI run id; B-PVB2 done and dropped (57a6153f)
- F6: B-TFJJ and B-NDUF cite D-V5L3's Consequences where B-QCG4 and gate-startup stood; D-ECQH's Consequences name B-NDUF (5aeb4952)
- F7: frames.sh's header and D-V5L3's Decision list the window closed with the view not whole beside short and never opened, as frames.sh's frames_judge voids (comment only) (6c58d3ae)
- F8: B-BCBM's Notes carry review 38's "unwhole" and seat/player, window/client items (9db8675a)
- F9: perf-hud's Evidence names the readout by the build folder, not a path; the Iris Xe terrain-spike candidate left Next for Harvest as `backlog (perf)` (7e1158e3)
- F10: limits' Evidence has a line for view-unwhole (D-ECQH, B-NDUF, B-WE6B) and one for bundle-cost (D-KYQJ, B-QC7N) (0f531ff7)
- pi review (Fable, review.out in the build host's build folder, U-R75OVCEW4EFG7YWA): 0 Must, 3 Should, 5 Nit, all applied in the review's commit: limits' Evidence pairs each CI run with its commit; L-O4XV's Why states de308a6e's queue as the present instead of citing L-VCVF's dropped "unmeasured"; the cadence bullet asks the count of counted merges only; frames.sh's header rewrapped; B-6XLF's past tense and limits' Next made exact
- dev-proc check: clean but for slice/devtools' Next (not this unit's); mise run check exit 0 (23 s); mise run test exit 0, the suite 90 s of 151 unmeasured (before the header's rewrap, a comment)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 branch CI 48801021754 passed (linux, windows); merged
- 2026-12-11 phase execute → finalize
