---
date: 2026-12-14
read_if:
  - you read or clear two or more histograms that workers record into together
  - a test compares the counts of two timing distributions
refs:
  - core/src/workers.rs#Pool::timings
  - core/src/workers.rs#Pool::record_job_timings
---

# L-H546MQYPGIWTA3RB Histograms that count one job each are read and cleared under one gate, or a job lands in one and not the other

## Observation
Each histogram is lock-free on its own, but a scan of all its buckets takes long enough for workers to finish jobs during it. Two scans in a row can catch a job in the second histogram and not the first. Main went red once this way, on the clean-link world test.

## Why it matters
A count that two distributions must share holds only if recording, reading and clearing are ordered against each other. The worker pool does this with one gate, shared by recorders and exclusive for whole reads and clears. The frame's own reads need no gate, since they take one histogram's totals. This stops being true if a job's samples become one record.
