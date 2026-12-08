---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - Every record fix in parts 1 and 2 of the overarching review, and the remaining F19-F22 items, is applied (stale decisions superseded rather than amended where the call changed; read_if lines fixed), or noted in Evidence as left to the owner's sheet or to a branch that already queues it
  - Every backlog drop, merge, narrowing and re-home in part 2 is applied; items with a TODO Why get their why or are dropped
  - 'Refs carry their decisions: part 1''s ref findings applied'
  - dev-proc check is clean
---

# task/records-sweep

## Purpose
Make the records true again: the whole-picture review's F19-F22 list (never done) and the overarching review of 2026-12-08 (review-overarching-2026-12-08.md beside the milestone), parts 1 and 2: record fixes, backlog drops, merges and narrowings, harvest lines that would make wrong records.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-4QZLB73KJAXJTJ6I Backlog review-1's open list and sweep the stale records

### Why
review-1's "backlog now" list (persistence engine, mod asset distribution, localisation keys, audio, death, brightness) was never backlogged and its riff is due for deletion, while D-XKHGXTMKAA3T5NQO refs a file inside it; accepted decisions carry stale claims, seven read_if lines will not fire, and some backlog items contradict the plan. Review F19 to F22 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md).

### Notes
Work through the lists in the review: record or drop each, replace stale decisions rather than amend, fix the read_if lines, merge or drop the backlog items.
- D-7RVPLTDD2HBAZ6VM still says UI mods and the base UI are Janet, while D-XWZZ4ZLC54CTEBWR (the UI spike) and the founding decisions chose Luau; supersede D-7RVPLTDD2HBAZ6VM with its sim-surface and no-pushed-code parts and Luau for UI.


## Next
Worker sweeping the records per the review report; owner's sheet drive-calls/2026-12-08-overarching.ask.json holds the calls it leaves.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
