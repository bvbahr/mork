---
created: 2026-12-23
priority: '1'
---

# B-FZXQMP424PBAECAG Time the suite on the performance governor, as its measuring host now runs

## Why
Since 2026-12-20 the suite's measuring host runs the performance governor, and the harness refuses a measured suite run on any but powersave, so no change has been timed since. The owner (2026-12-22, sheet view-and-gates, on suite-time-gate) let such changes merge untimed for now and asked to switch the timings to performance instead.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Support work; it unblocks the timings owed by task/largest-view and task/view-settings.
- tools/harness/src/verdict.rs#powersave is the one rule. It also covers the reference machine's frame and tick figures, whose budgets were set on powersave (D-CBCY4M2MH23FPM7A, L-B4FDU6J4UGHQGRBS): those stay on powersave. Only the suite's timed run changes, so the rule needs the kind of run.
- Amend D-4DCUEZRCVRYPM5K4. The 151 s was set on powersave: take three counted runs on performance and ask the owner what the limit becomes.
