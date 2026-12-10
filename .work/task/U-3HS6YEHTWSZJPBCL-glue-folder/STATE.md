---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'two worktrees'' mise run test at once no longer share the measurement glue''s run folder: each run of scripts/measure-test.sh works in a folder of its own under the build, removed after'
  - a test or a scripted check runs two glue runs at once and both pass; the glue's time on the suite is no worse
  - mise run check and the full mise run test pass; CI green on both jobs
---

# task/glue-folder

## Purpose
Stop parallel suites on one build host failing each other's measurement glue (B-3IAUGL2CP436LRAN).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-3IAUGL2CP436LRAN Two worktrees' suites share the measurement glue's run folder

### Why
Two worktrees' `mise run test` at once share $MORK_BUILD/<hash>/run/measure-test, and each fake deploy tramples the other's, so the measurement glue fails for both (budget_run_measures: 'client-test' is not one of bundle-run.sh's runs). Give scripts/measure-test.sh a work folder of its own run (mktemp under the build), or hold a suite lock over it.

### Notes
From task/content-fetch. A sibling of B-Y3PR7WZVAVYG7LW5 (the fixtures' fetch racing between worktrees). Matters more on deb15, where three coders' suites overlap.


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
