---
created: 2026-12-22
---

# B-TS3CYMIP2E5PP3QZ On Windows the client's first frame is charged with waking the graphics card

## Why
Overarching review 76, finding 2 (low). `require_world_gl` in `client/src/window_main.c` makes two OpenGL contexts before the `launch-to-main-end` mark, so on Windows a sleeping card wakes inside the time counted as the client's own (D-CBCY4M2MH23FPM7A leaves that wait out).

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Move the mark, or the check, so that the check lies in the span left out, and say so where the marks are read (`tools/harness/src/trial/logs.rs`). Linux stays as it is.
