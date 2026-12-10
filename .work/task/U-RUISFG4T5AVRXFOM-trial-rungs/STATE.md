---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - harness trial reads the players scenario's figures from a rung run's log as world.sh prints it through libtest, proven by a test fed that log shape
  - the view trial's rungs are judged on the trial's budgets, not failed by a gate that measures presentation pacing rather than a budget (or the gate's place in a rung is justified and the rungs chosen so it holds), proven by a test
  - CI green on the branch
---

# task/trial-rungs

## Purpose
The players and view trials run through on the reference machine: the players trial reads its scenario's line behind libtest's own 'test <name> ... ' prefix, and the view trial's low rungs are not failed by frames.sh's unsynced-pacing gate on a machine that presents slower than it draws (slice/limits Evidence and Next)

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
