---
phase: finalize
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
Bring ci.yml in line with D-SC4FSQVV67QKFLLA: CI runs on pushes to main and by dispatch on a branch, never through a pull request.

## Scope
In: ci.yml's triggers and concurrency group, and every comment, doc and record that still speaks of pull requests as a way CI runs.
Out: the reviews of 2026-12-08, which report what was true when they were written.

## Context & constraints
The header comment already says "Only main is pushed here; a branch is run by dispatch." (task/review-doc-fixes). Nothing else in ci.yml reads `github.event` or branches on the event name.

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
- ci.yml has no pull_request trigger and keys its concurrency group on github.ref: 68b89a5. `on:` holds push (main) and workflow_dispatch only; the group is `${{ github.workflow }}-${{ github.ref }}`. Nothing else in ci.yml reads `github.event` or `github.event_name`. An rg for pull request, PR and pull_request over the repo finds no other comment, doc or record that says CI runs on a pull request. The only hits left are D-SC4FSQVV67QKFLLA, which rules pull requests out; the reviews of 2026-12-08, which record what was true then; and this unit's own text.
- a dispatched run on the branch is green: run 48219804125 on roobie/mork, dispatched on task/ci-no-pr at 68b89a5. linux passed in 9m27s (check, test, assets, scenarios) and windows in 2m29s.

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
- 2026-12-09 dropped the pull_request trigger; the concurrency group keys on github.ref
- 2026-12-09 phase execute → finalize
