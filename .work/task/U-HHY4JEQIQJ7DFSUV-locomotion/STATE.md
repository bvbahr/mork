---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - 'slice/avatar PLAN.md step 3''s done-when criteria hold: two replicas fed the same snapshot stream derive identical states per tick; a scenario takes a scripted player through idle, walk, run and jump; shots from a second client'
  - CI green on the branch
---

# task/locomotion

## Purpose
A doll moves by its gaits: the derived motion replaces table::Locomotion, with gaits, the airborne hold, the lower-body turn and reverse, fed by remotes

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
- 2026-12-08 phase initialize → execute
