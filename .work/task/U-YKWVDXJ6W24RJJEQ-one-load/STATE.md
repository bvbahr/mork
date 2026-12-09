---
phase: execute
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'Shared content is loaded, validated and identified through one load: SharedContent::load, with ServerLocal, ClientLocal and validate_folder for the local rules, as PLAN step 1 of slice/cache lists'
  - The source tests, cross-file rule tests, Manifest::kinds tests, RoleMap parse test and payload round trip that PLAN step 1 names pass, with CI green on linux and windows
  - 'perf: the start-up content reads measured before and after on the reference machine (content-footprint and content-load marks, the server''s start)'
---

# task/one-load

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
