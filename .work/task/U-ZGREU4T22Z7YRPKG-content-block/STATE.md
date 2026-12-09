---
phase: execute
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the held content record holds the palette, block colours, worldgen, the habitus table, the identity and the client's resolved build block and crowd kind besides the kinds, all in the content block, its footprint judged against content_block_budget_bytes
  - MorkConfig and MorkSettings lose the fields PLAN step 3 names; mork_core_content returns the borrowed MorkContent; the C client loads its content block from --content before it connects and reads palette, habitus and build block from it
  - 'PLAN step 3''s tests pass (allocation: no net heap; the BadState cases; null asset folder holds no kinds; each failure sets its MorkDecline), the C client''s tests and shots, CI green on linux and windows'
  - '''perf: the content block''''s and process block''''s bytes before and after on the reference machine'''
---

# task/content-block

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
