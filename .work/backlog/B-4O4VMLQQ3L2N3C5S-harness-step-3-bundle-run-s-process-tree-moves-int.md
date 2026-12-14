---
created: 2026-12-09
---

# B-4O4VMLQQ3L2N3C5S Harness step 3: bundle-run's process tree moves into tools/harness

## Why
task/harness-language's step 3: bundle-run.sh's job is supervising a process tree that must die with its connection, which it does in shell with kill_tree, as `timeout` moves its child to a process group of its own (L-DC3NCOM2VDYIVQR5). That is the harness's supervisor's job, built in step 2.

## Notes
- Its own unit, after step 2's (B-TFJJWMMNKLCORSTS, the supervisor it reuses). Its records: D-ZPKOLVF6FK4D3ZIK (bundle-run) and L-DC3NCOM2VDYIVQR5.
- The run lists (runs, measurements, drawn, recorded) moved into tools/harness/src/runs.rs in step S6 (D-I3UKZSZE2QMU7C2C); step 3 keeps only bundle-run.sh's process tree.
