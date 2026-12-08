---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - Every 'record fix' of part 1 and every contradiction, dead id, drop, merge and unit-doc item of part 2 is applied or noted as an owner call on drive-calls/2026-12-08-overarching-2.ask.json
  - Each code finding (part 1 code-wrong items; part 3 N12, N13, N16, N17, P6-P13; part 4 A1-A3) is a backlog item or folded into the one it names
  - task/review-doc-fixes' scope lists part 4 B-G and part 1's comment fixes, with part 4 G's moot items dropped and moved ones re-sited
  - dev-proc check clean
---

# task/records-sweep-2

## Purpose
Apply the second overarching review's record findings (review-overarching-2026-12-08b.md parts 1 and 2), record its code findings as backlog, and widen task/review-doc-fixes with its doc and comment findings (parts 1, 3, 4).

## Scope
In: record fixes on main (decisions, learnings, backlog, open units' docs); code findings as backlog items; task/review-doc-fixes' checklist.
Out: code and comment changes (task/review-doc-fixes, task/naming-calls); anything that waits on a call on drive-calls/2026-12-08-overarching-2.ask.json, noted "(owner call: <id>)" where it touches an item; avatar STATE and DESIGN beyond one Next line (the avatar task).

## Context & constraints
Records hold only why plus cues; superseded text is replaced, not amended; one term for one thing (AGENTS.md, PILLARS.md). Nothing is built or run.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Applied on main in 376cad7 (decisions, learnings), f683dae (backlog merges, drops, retitles, notes), 4190288 (11 new backlog items from the code findings), 32c1ff6 (open units' docs, review-doc-fixes' checklist); dev-proc check clean before each. Owner calls noted in the items they touch: content-block (B-H7WQ, B-GE4I), desk-cap and tick-clock (B-5MJ6, B-LCRK), base-name (B-B5CA, B-RP6Q), server-extents (B-TGJ3, B-AIOM), look-word (naming-calls), quiet-rob1 and suite-stamp-close (suite-stamp), doll-clips (avatar). Not changed, as history: supersedes fields and their context, 'was B-…', 'merged from', 'Promoted from backlog' and dated Log lines.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: no performance surface: records only, nothing built or run; merged performance items keep their perf mark (B-5MJ6, B-53SR, B-5PIZ, B-7YKV)

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 part 1 and part 2 record fixes applied to decisions and learnings
- 2026-12-08 backlog curated: merges, drops, retitles, stale notes, empty Notes filled
- 2026-12-08 code findings recorded as backlog: B-KJRQ, B-F6YT, B-UZSG, B-MAD5, B-RP6Q, B-AIOM, B-I7UW, B-B5CA, B-NGDY, B-HDOS, B-TGJ3; folded into B-PNP4, B-BCBM, B-62M6, B-GE4I
- 2026-12-08 unit docs: suite-stamp, naming-calls, project and shared-world logs, shared-world PLAN.md, avatar Next, review-doc-fixes' checklist
- 2026-12-08 phase execute → finalize
