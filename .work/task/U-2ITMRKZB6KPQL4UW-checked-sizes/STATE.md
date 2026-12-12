---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - every size the C client computes from content, the network or a server-chosen count (allocation sizes, buffer lengths, element counts times strides) uses C23 ckd_* checked arithmetic, and an overflow is refused visibly instead of wrapping; the sites are listed in Evidence
  - a test drives at least one such site with values that would wrap and sees the refusal
  - the C lint (scripts/lint-c.sh, clang-tidy) or a check fails on a new unchecked multiplication feeding an allocation, if a reasonable rule exists; otherwise the reason is recorded
  - mise run check and mise run test pass; branch CI passes on all three jobs
---

# task/checked-sizes

## Purpose
TODO: why this unit exists, in one or two sentences.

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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
