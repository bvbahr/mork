---
created: 2026-12-04
---

# B-XEFJO63PLFZXO4AF Perf: measure a UI script that works every frame, and the UI's timing on Windows

## Why
Performance work. The 3 ms criterion was measured on a screen whose script runs only when the view changes, so the script thread's cost under steady work is unmeasured.

## Notes
- The rob1 `ui-screen` run counted 2 script frames over 607. A screen with animated content would run the script every frame.
- On Windows, `GetThreadTimes` advances once per scheduler tick (about 15.6 ms), so the supervisor's budget and the ui-script timing are coarse there.
