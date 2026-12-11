---
phase: execute
parent: U-45X757YODQ7ARBVM
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'content: zombie_1, the test hunter, sight/hunt fields, seen_from_level and seen_range_at_threshold, and the per-kind range table load and are validated (PLAN 1.1 tests pass)'
  - core gains the line-of-sight query, agreeing with Beam::light_at, the beam's tests unchanged (PLAN 1.2)
  - core perception answers unavailable / out of sight / dark / hidden / seen in DESIGN's order, with every PLAN 1.3 case tested, the field-edge case included
  - mise run check and mise run test pass on the branch; CI linux and windows green
---

# task/zombie-sight

## Purpose
Steps 1-3 of slice/zombie's task 1 (PLAN.md): the zombie's content, the line-of-sight query and core perception, the pure-core half of the tracer, cut at the plan's own seam so the server half builds on a reviewed base.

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
