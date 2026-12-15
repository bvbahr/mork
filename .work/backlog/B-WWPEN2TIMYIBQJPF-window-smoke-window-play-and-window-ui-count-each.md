---
created: 2026-12-15
---

# B-WWPEN2TIMYIBQJPF window_smoke, window_play and window_ui count each visit's leave as waits, as the frame runs and client_test do

## Why
After S7b the frame runs and client_test count each visit's leave as `waits` in their guards (`visit_span`, `client_guard`). window_smoke.rs, window_play.rs and the per-attempt counts in window_ui.rs still count it another way, so a visit's leave is one wait in some runs and none in others, and a guard derived from them is off by that wait.

## Done-when
- window_smoke, window_play and window_ui count each visit's leave as `waits`, as the frame runs and client_test do

## Notes
TODO
