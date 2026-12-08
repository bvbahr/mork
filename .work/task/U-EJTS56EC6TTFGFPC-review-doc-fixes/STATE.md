---
phase: initialize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - Every comment and doc finding in part 4 B-G, and the dead-id findings of parts 1 and 3, is fixed after checking it against the code, or noted in Evidence as wrong or overtaken by fit or content
  - No code comment or doc cites a record id that does not exist (a scan shows it)
  - CI green on the branch
---

# task/review-doc-fixes

## Purpose
The overarching review's comment and doc fixes (review-overarching-2026-12-08.md beside shared-world, part 4 sections B-G and the dead ids in parts 1 and 3), plus the four comments citing ids the records sweep dropped: client/src/world_target.h (B-AZKR), core/src/session.rs:12 (B-O4KT), server/src/residency.rs:2 (B-TNUS), server/tests/allocation.rs:5 (B-QT3V). Starts once slice/fit and slice/content are on main, which rewrite much of the same code.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
