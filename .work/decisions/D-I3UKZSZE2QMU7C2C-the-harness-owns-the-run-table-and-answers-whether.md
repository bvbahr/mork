---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - you add a run to bundle-run.sh or change which runs measure
  - you change how deploy holds a run's logs or how the gate judges a run
refs:
  - tools/harness/src/runs.rs#TABLE
  - tools/harness/src/runs.rs#Run::measures_in
  - tools/harness/src/verdict.rs#Measures
  - tools/harness/src/verdict.rs#run_tell
  - tools/harness/src/verdict.rs#logs_hold
  - tools/harness/tests/checkout.rs#bundle_run_handles_every_run_in_the_harness_table
  - scripts/budget.sh#budget_run_measures
supersedes:
  - D-C7EIVDWGT2AQC2Z7
---

# D-I3UKZSZE2QMU7C2C The harness owns the run table and answers whether a run measures, in-process and for the shell gate

## Context
D-C7EIVDWGT2AQC2Z7 kept bundle-run.sh's lists in shell and had budget.sh pass the harness whether a run measures as a word (`measures` or `nothing`) until step 3. In slice harness-process (Q3, owner 2026-12-14), runs moving into the harness need to know in-process whether they measure without shelling back to bundle-run.sh or duplicating the lists.

## Decision
The harness owns the single run table (`tools/harness/src/runs.rs#TABLE`), recording for each named run whether it measures, whether it draws and whether the results store keeps it. Both the harness's gate in-process and the remaining shell wrappers ask that table and the display environment whether a run measures (`tools/harness/src/runs.rs#Run::measures_in`), rather than maintaining separate lists or passing a word across the shell boundary. The harness alone still writes and reads the answer file in a run's logs (`tools/harness/src/verdict.rs#run_tell`, `tools/harness/src/verdict.rs#logs_hold`).

## Why
One source in Rust lets both moved harness runs and remaining shell wrappers agree on whether a run measures without a second list or a shell-to-Rust word that could drift. Keeping the logs' answer writer and reader in the harness preserves one writer and reader across machines.

## Consequences
Moving a run in or out of measurements in `tools/harness/src/runs.rs#TABLE` moves its wait, its lock, its verdict and its logs check together; `bundle-run.sh`'s dispatch arms are held to the table by `tools/harness/tests/checkout.rs#bundle_run_handles_every_run_in_the_harness_table`.
