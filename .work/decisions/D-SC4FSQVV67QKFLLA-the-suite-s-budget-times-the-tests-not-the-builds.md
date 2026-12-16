---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you change the suite budget, the pre-commit check or CI
  - a cold build seems to break the test budget
refs:
  - scripts/budget.sh
  - .github/workflows/ci.yml
  - tools/harness/src/verdict.rs#budget
supersedes:
  - D-SBD2YLMUDS6ZXK2L
---

# D-SC4FSQVV67QKFLLA The suite's budget times the tests, not the builds; CI is the GitHub workflow, dispatched on a branch before it merges

## Context
The lean cycle (D-4DCUEZRCVRYPM5K4) gives the suite a budget, and a cold clone spends most of its time building. D-SBD2YLMUDS6ZXK2L let a scripted clean-clone run stand in for CI while origin was a Gitea with no runner, until mork ran on GitHub's runners. That came on 2026-12-04 (owner): origin is GitHub and the workflow runs there. The repo is public; the game's content and mods, not yet begun, stay private when they are made (owner, 2026-12-08; B-6K6IQMTBLIKOY6JC), and today's content is engine and test content.

## Decision
The budget counts the suite's steps, not the builds before them. CI is the GitHub Actions workflow, run on every push to main that changes anything outside `.work/` (a records-only push owes none, owner) and dispatched by hand on a branch before it merges.

## Why
A budget that counts a cold build fails on the machine, not on the tests, and teaches people to raise it. Hosted runners are clean machines nobody keeps, so the stand-in has nothing left to stand in for; dispatching a branch rather than opening a pull request keeps the run as compute, outside the review flow (owner).

## Consequences
A branch is only as checked as its last dispatched run; main's code is checked after it moves, at the pushed head. Public CI must run without the private content, as long as that content stays private.
