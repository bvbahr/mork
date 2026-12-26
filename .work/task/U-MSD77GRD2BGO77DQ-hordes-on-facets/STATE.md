---
phase: initialize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - on the set new-ground no zombie of a horde comes out above a building's floor, and over a tunnel each stands above its crown
  - each of 24 drawn places on natural land of at most 35 degrees gives at least one zombie, none overlapping, none moving once it stands
  - a horde that came out on a slope folds whole and comes out whole again
  - the coming-out cases on the new ground hold 0.5 ms at the 99th percentile on the reference machine
  - on a world without facets not one placed position changes
---

# task/hordes-on-facets

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Waits for mork-looks-2's round: it starts on a branch from task/woods-and-rocks once the rock rule is in task/new-ground and task/woods-and-rocks (the shelf's new-ground/before-main.md, "Who does what"). The brief is written and reviewed: horde-on-facets.md among the shelf's briefs. What it knows of a house stays in one function beside `map_column_top`, which the planned buildings rewrite.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
