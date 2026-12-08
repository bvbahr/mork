---
created: 2026-12-08
---

# B-XCZPWK7FPDMTRAYQ The windowed client ignores --crash-test

## Why
An option the windowed client accepts and ignores reads as working: a run or a test that passes `--crash-test` to it gets a normal run, so a crash-handling check can pass having tested nothing.

## Notes
The windowed client accepts `--crash-test` and ignores it (`client/src/launch.c`). Refuse it there, or move it out of the shared options.
