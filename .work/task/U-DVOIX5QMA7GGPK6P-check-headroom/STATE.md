---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - check's shell analysis step lints the same files with the same rules and fails on the same faults, proven by a planted fault in a script and in a library
  - check's total on CI's linux runner leaves at least 10 s of headroom, shown on two runs
  - mise run test passes
---

# task/check-headroom

## Purpose
The pre-commit check runs at 45–62 s of its 60 s budget on CI's linux runner, on main and every branch alike, so it fails on noise; shell analysis is the largest step (26 s), one serial shellcheck over every script and library.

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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
