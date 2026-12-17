---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - Before the first push, a squash with more than one parent, or an unpublished code commit beneath it, is refused by name; legitimate single-parent records-only commits and already-pushed retries pass
  - Every code commit after the active review boundary needs a counted record or a named, validated exemption; the unnamed legacy forms no longer answer for one
  - integrate-test covers review 66's four ancestry cases and an interrupted-push recovery with each unnamed form; refusals leave origin, checkpoints, sizes and pruning untouched
---

# task/integrate-ancestry

## Purpose
Review 66 findings 1 and 2: integrate's first push must carry only tested or records-only history, and an unnamed exemption must not answer for a new code commit.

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
