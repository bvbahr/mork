---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - changing budgets for trials or measured scenarios
refs:
  - tools/harness/trials.json
  - tools/harness/src/trial/plan.rs#Plan
  - server/tests/support/mod.rs#budget
---

# D-APKUHR52VNNUY25O Limits trials and measured scenarios share one source of budget values

## Context
A trial asks how much fits; the measured scenarios ask whether a fixed load fits. Different answers at the same load must not come from two copies of a threshold.

## Decision
The measured scenarios and limits trials share trials.json as the source of budget values, including server tick, load overruns, missed ticks and send rates (D-CBCY4M2MH23FPM7A, D-XZPKTZAKR3B25SHE).

## Why
Keeping server targets in test constants apart from the measured run would let one drift silently. A shared target does not require the same workload or verdict.

## Consequences
Changing a shared budget affects both readers. No trial needs a new load for this agreement: missed ticks and load overruns alone still indicate a host-bound players rung, not a player limit.
