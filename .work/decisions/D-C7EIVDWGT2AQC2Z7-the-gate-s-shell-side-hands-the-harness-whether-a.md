---
status: accepted
date: 2026-12-09
read_if:
  - you add a run to bundle-run.sh or change which runs measure
  - you change how deploy holds a run's logs or how the gate judges a run
refs:
  - scripts/budget.sh#budget_answer
  - tools/harness/src/verdict.rs#Measures
---

# D-C7EIVDWGT2AQC2Z7 The gate's shell side hands the harness whether a run measures as a word; the harness alone writes and reads the answer in a run's logs

## Context
Whether a run measures, and so waits for a quiet host, is judged void and has its stamp held by deploy, is decided by bundle-run.sh's lists (its runs, measurements and drawn runs) and the run's environment. task/harness-language's step 1 moved the verdicts into tools/harness; bundle-run.sh, the lists' home, moves only in step 3.

## Decision
The gate's shell side asks budget_run_measures and hands the harness its answer as a word, `measures` or `nothing` (budget_answer); the harness judges by that word and never reads the lists. The answer's file in a run's logs, which deploy reads on another machine, is written and read by the harness alone (`harness run-tell`, `harness logs-hold`).

## Why
Reading the lists from the harness as well would make a second source of which runs measure, and teach the crate a shell script's output before step 3 makes the lists its own. A word keeps the shell the one source and the harness the one judge; one writer and reader of the answer file gives its format one home, so the target's answer and deploy's reading of it cannot drift.

## Consequences
A run moved in or out of bundle-run.sh's lists moves its wait, its lock and its verdict together. Step 3 moves the lists into the harness, and the word goes with them.
