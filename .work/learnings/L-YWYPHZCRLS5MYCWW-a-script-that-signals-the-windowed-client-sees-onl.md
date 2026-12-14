---
date: 2026-12-09
read_if:
  - you add a client stdout line a script reads
  - a window script waits for a line the client printed
refs:
  - client/src/window_main.c
  - tools/harness/src/run/window_play.rs
  - tools/harness/src/window.rs#close_window
---

# L-YWYPHZCRLS5MYCWW A script that signals the windowed client sees only the lines it flushed

## Observation
A script that ends the windowed client with a signal sees only the stdout lines the client flushed before it; a line still in the buffer is lost with the process. The camera and viewpoint-shot lines were unflushed, so the first CI run of task/ticks-given waited for a line the client had already printed into its buffer and failed in window play. The lines a script reads (visit_log, report, and the camera and viewpoint-shot lines) are flushed as they are printed.

## Why it matters
A line a script waits for that is not flushed looks like a client that never got there. No script signals the windowed client any more (the harness's window-play run closes its window, task/window-clean-end), but the rule stands for its real cause: a line a script waits for while the client still runs must be flushed where it is printed; only lines read after the client's own exit are safe unflushed.
