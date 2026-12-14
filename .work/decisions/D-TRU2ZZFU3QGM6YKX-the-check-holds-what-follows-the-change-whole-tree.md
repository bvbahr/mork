---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - you add a lint, an analyzer or a step to the check or to analysis
  - CI's Analysis step fails or nears its budget
  - you wonder why the local check passed and CI failed
refs:
  - scripts/check.sh
  - scripts/analysis.sh
  - scripts/lint-c.sh
  - scripts/lint-shell.sh
  - .github/workflows/ci.yml
  - tools/harness/tests/checkout.rs
---

# D-TRU2ZZFU3QGM6YKX The check holds what follows the change; whole-tree path analysis runs once per CI run in a budgeted Analysis step

## Context
The per-commit check had grown to about 60 s on CI's slowest runners, mostly from whole-tree path-sensitive analysis: shellcheck following every sourced library, clang's path analyzer, and gcc's -fanalyzer. Their cost follows the size of the tree, not the size of the change, so it grows with every file added (task/check-speed).

## Decision
- The owner's call (sheet 2026-12-14-check-speed-design, analyzers-placement=ci-only): the check holds the lints whose cost follows the change, and the cheap whole-tree rules.
- The path-sensitive and whole-program analyses run once per CI run, in an Analysis step between the check and the tests, under a budget of their own. Locally they run on demand.
- Both stay thin shell steps; a parser that outgrows shell goes into tools/harness (D-SW75FPCZYXXXX77O).

## Why
A commit pays only for what it can break. The analyses still gate every CI run with the same coverage, so nothing reaches main unanalysed. Holding them to their own budget shows their growth apart from the check's. Running the check without parallel lanes keeps it simple and its step times readable.

## Consequences
A fault that only the analyzers see fails CI's Analysis step, not the local check. Run `mise run analysis` before pushing a change to C or shell that the analyzers might flag. The analysis budget starts at 60 s, and is tightened once CI runs cover the slowest runner class.
