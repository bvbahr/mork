---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you change the suite's or check's time budget or how a step is timed
  - you move a rule between budget.sh and tools/harness
refs:
  - tools/harness/src/verdict.rs
  - tools/harness/src/runs.rs
  - scripts/budget.sh
---

# D-EO3FNQ5PABCIKKM3 The budget arithmetic lives in the harness with the verdicts; budget.sh keeps the step runner and the fd 9 wrappers

## Context
task/harness-language's design first left the budget arithmetic (what a run took of its budget, and whether it went over) in budget.sh and moved only the verdicts into the harness. The suite's judgement needs took and over between its void and its fail verdicts.

## Decision
The budget arithmetic moved into the harness with the verdicts (`harness budget`), so the step runner and the judge hold one copy. `scripts/budget.sh` keeps the step runner (calling `harness budget` once to judge a run), the fd 9 lock and wait wrappers, and the thin measurement-run gate wrappers that ask the harness's run table (`tools/harness/src/runs.rs`, owner's Q3 call on 2026-12-14).

## Why
Left in shell, the rule would have had a second copy in the harness's judge, or the judge would have called back into the shell for it. One rule in one place outweighs keeping a sum in shell.

## Consequences
check.sh's budget_finish builds the harness, which costs it little beside its clippy. The suite's budget (D-SC4FSQVV67QKFLLA) is held by the harness's arithmetic while budget.sh still times its steps.
