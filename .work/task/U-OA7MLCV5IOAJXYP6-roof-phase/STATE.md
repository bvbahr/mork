---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The measured scenario has a roof phase whose four rates are judged against their budgets in trials.json, and a release run of it passes on the build host
  - One measured scenarios run on the reference machine judges the roof phase, its figures in Evidence
  - The roof tests still assert the tick budget and delta counts; mise run check and mise run test pass
---

# task/roof-phase

## Purpose
Give the roof's four rates (world.roof clean and lossy, burst and steady) a judge: a roof phase in the measured scenario, with its own world, settle and lossy link, judged against trials.json's budgets in the daily run. The owner's add-phase answer on the 2026-12-11-scenario-budgets sheet.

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
