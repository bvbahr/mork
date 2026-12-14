---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - everything PLAN.md S1 lists under Adds, Paths, Guards and Deletes is in the tree, and scripts/client-test.sh and env.sh's wine_path are gone; wine_runner and variant_runner stay in env.sh
  - 'each proof PLAN.md S1 lists holds: line-wait unit tests, the HUP/INT/TERM integration test leaving nothing running and no verdict at 128+n, a failed start saying why with its log, the suite''s client linux and client asan steps, MORK_WINE=1 for the windows client-test and the windows unit and ui runs (Evidence), measure-test.sh''s deploy cases green'
  - the harness build baseline (cold and warm dev, release) is taken on the measuring host on S1's base commit under the suite-measure lock, and recorded in the slice's Evidence
  - every reference to what S1 deletes is repointed (rg over the whole tree, PLAN.md's Records list), check, analysis and the suite pass, and the measured suite stays within 151 s
---

# task/harness-supervisor

## Purpose
harness-process step S1: the harness's process supervisor, and client-test moved onto it (PLAN.md S1).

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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
