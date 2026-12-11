---
created: 2026-12-11
---

# B-LWY5EGXUKNF5F25H Hide nextest's progress bar in suite-measure's run on the measuring host

## Why
suite-measure runs the suite on the measuring host under `ssh -tt`, so nextest sees a terminal and draws its progress bar: a counted run's log was 1.4 MB of redraws (task/suite-stamp's counted runs), which buries the lines the Evidence quotes.

## Notes
The run there could tell nextest to hide it (its `--hide-progress-bar`, or `NEXTEST_HIDE_PROGRESS_BAR`), or suite-measure could run without a terminal if the lock and signal handling allow.
