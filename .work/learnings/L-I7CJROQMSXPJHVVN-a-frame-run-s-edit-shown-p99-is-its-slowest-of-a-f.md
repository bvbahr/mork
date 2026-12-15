---
date: 2026-12-15
read_if:
  - you compare a frame run's edit-shown figure with an anchor or a base run
  - a scenarios compare flags edit-shown
refs:
  - capi/src/timings.rs#MorkTiming
  - tools/harness/src/run/frame_run.rs#FRAME_EYES
---

# L-I7CJROQMSXPJHVVN A frame run's edit-shown p99 is its slowest of a few dozen edits, so one run cannot judge it

## Observation
On the reference machine, frame-eyes' `edit-shown` p99 read 0.27 and 4.02 s in two runs of the same main, 2.09 and 5.46 s in two runs of a branch that did not touch how it is measured, and 1.6 to 8.0 s in the shell's earlier runs. A visit makes only 6 to 30 edits, so its p99 is its slowest edit.

## Why it matters
One run's `edit-shown` p99 is a single wall-clock sample, so it cannot show a regression or a fix against an anchor. Judge it against runs of the base taken in the same session around the candidate's (a sandwich) and its history, or count more edits before reading a percentile.
