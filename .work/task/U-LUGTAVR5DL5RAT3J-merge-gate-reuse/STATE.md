---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - AGENTS.md says a unit runs its affected tests while iterating and one passing full suite on the candidate it sends to review, again only when later changes, unclear coverage or its plan call for it; CI, measured runs, the merge gate and the records-only exception unchanged
  - integrate accepts a merge without a local full suite only when a green CI run of the branch tested a commit whose tree equals the squash's tree, verified before the push; otherwise it requires the local gate as today; main's CI after the push unchanged
  - 'integrate-test covers: an equal tree reused, a differing tree refused, a red or missing branch run refused'
---

# task/merge-gate-reuse

## Purpose
The owner chose (drive-calls/2026-12-17-suite-cost): a unit iterates on its affected tests and runs the full suite once on its review candidate; and a merge skips the lead's local full suite when a green CI run on the branch tested exactly the tree the squash produces. Both cut repeated full-suite runs without merging anything untested.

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
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
