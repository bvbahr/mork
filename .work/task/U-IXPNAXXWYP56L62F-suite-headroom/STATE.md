---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - the Rust tests' test-seconds on the measuring host fall by at least 20 below main's 257.5 at the same tests, with every check each changed test made still made
  - a counted suite run of main with the change, on the measuring host, takes at most 146 s
  - check and the suite pass
---

# task/suite-headroom

## Purpose
Buy the measured suite headroom under its 151 s by making tests cheaper (D-4DCUEZRCVRYPM5K4): main runs 149-150 s, and the ts-content slice's 13 needed content tests (about 10 test-seconds) put it at 152-155 s.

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
