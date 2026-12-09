---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - ci.yml has no pull_request trigger and keys its concurrency group on github.ref, as D-SC4FSQVV67QKFLLA has it
  - a dispatched run on the branch is green
---

# task/ci-no-pr

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-F6YTIXB3WYRK4P3T CI runs on pushes to main and by dispatch only, not on pull requests

### Why
D-SC4FSQVV67QKFLLA has CI run on pushes to main and by dispatch on a branch rather than through a pull request, but .github/workflows/ci.yml keeps the pull_request trigger and keys its concurrency group on the pull request number, a path the decision rules out.

### Notes
From the second overarching review of 2026-12-08 (part 1, code against record). Remove the trigger and key the group on github.ref; the header comment that says "anything else arrives as a pull request" is task/review-doc-fixes'.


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
