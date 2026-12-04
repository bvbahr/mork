---
status: accepted
date: 2026-12-04
read_if:
  - you change the suite budget, the pre-commit check or CI
  - a cold build seems to break the test budget
refs:
  - scripts/budget.sh
  - .github/workflows/ci.yml
---

# D-SBD2YLMUDS6ZXK2L The suite's budget times the tests, and a scripted clean-clone run stands in for CI

## Context
The lean cycle (D-LLHSP6UXEYNJMLBR) gives the suite a budget, and a cold clone spends most of its time building. mork's origin is a self-hosted Gitea with Actions enabled but no runner, and the owner will publish mork on GitHub later, without its content and mods.

## Decision
The budget counts the suite's steps, not the builds before them. Until mork runs on GitHub's runners, a scripted run of the CI workflow's steps on a clean clone is CI; the workflow is kept in GitHub Actions form for then (B-6K6IQMTBLIKOY6JC).

## Why
A budget that counts a cold build fails on the machine, not on the tests, and teaches people to raise it. A runner on the LAN would be infrastructure to keep for a stopgap; the owner chose the scripted run (2026-12-04).

## Consequences
Nothing guards main between scripted runs. Public CI must run without the private content.
