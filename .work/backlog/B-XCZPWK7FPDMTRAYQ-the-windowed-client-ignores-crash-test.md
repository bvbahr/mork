---
created: 2026-12-08
---

# B-XCZPWK7FPDMTRAYQ The windowed client ignores --crash-test

## Why
TODO: the need or problem, and who has it.

## Notes
The windowed client accepts `--crash-test` and ignores it (`client/src/launch.c`). Refuse it there, or move it out of the shared options.
