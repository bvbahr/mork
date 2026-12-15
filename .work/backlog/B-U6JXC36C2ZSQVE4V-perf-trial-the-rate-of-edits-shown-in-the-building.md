---
created: 2026-12-12
---

# B-U6JXC36C2ZSQVE4V perf: trial the rate of edits shown in the building client’s view

## Why
A steady view misses what rebuilding a visible mesh costs the frame. The highest sustainable edit rate needs the client to see its own work, not just a server throughput figure.

## Notes
From slice/limits. Reuse the trial driver and a rate argument to `harness run dig`. Alternate break and place in view at intervals of 15, 8, 4, 2 and 1 server ticks, down to one request a tick (D-6SOY4R5SXJMLFWWL). Report builds shown per second, edit-shown, mesh-job and terrain-upload p99; judge the frame budgets, not the server's whole-visit tick. B-DA4DK4U6PXFMSSZW covers opening a measured window around edits.
