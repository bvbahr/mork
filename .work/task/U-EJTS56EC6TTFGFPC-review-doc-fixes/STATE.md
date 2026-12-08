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
Starts once slice/fit and slice/content are on main. From the owner (2026-12-08): PILLARS' check-before-commit sentence says the hook runs where a clone enables it (git config core.hooksPath .githooks, as the hook's header says) and CI is the gate; on rob1 CI is the gate and the hook stays off, so setup does not set it. PILLARS.md:50 'every commit keeps .work/ current' follows AGENTS.md's ruling (a branch edits only its own unit's documents).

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
