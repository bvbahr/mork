---
created: 2026-12-04
---

# B-QOFKQFYNQF2MXYAF Tighten measurement precision before budgets are judged against it

## Why
perf. The per-connection peak send rate includes the handshake, the histograms read percentiles up to an eighth high (8 sub-buckets per octave), and CI's timeouts are 15 minutes. Judging a slice against D-CBCY4M2MH23FPM7A with these overstates its cost or hides a hang.

## Notes
Budgets use the steady-state rate, as the scenario's between-readings rate does. Raise histogram precision or report the bound with each percentile. Set CI timeouts from a first real run.
