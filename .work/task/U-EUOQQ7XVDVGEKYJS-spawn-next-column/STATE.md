---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'a seat whose covered columns are walled to the world''s top (a pillar) spawns in the nearest column along x with room for the body, standing on its highest ground; never inside rock: a test with a pillar over the spawn column'
  - the search is bounded and its cost stays within the join's measured cost (about 52 us a join today); a world with no room in the bound declines or reports rather than placing in rock, tested
  - 'D-2A5WZM4ZFZPHHUAU amended by the lead from the branch''s report: the spawn column is the seat''s function unless walled; CI green on the branch'
---

# task/spawn-next-column

## Purpose
Never place a joining player inside a block: when the seat's column has no room for the body anywhere over the ground, try the next column along x that has room (owner, spawn-fetch sheet: pillar-fallback = next-column, spawn-no-wait comment).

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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
