---
date: 2026-12-04
read_if:
  - you measure frame or GPU times
  - you run a client on a host without a display
refs:
  - tools/harness/src/stamp.rs
  - scripts/env.sh
---

# L-HIBYQSNT77ESV437 A window on a composited desktop inflates GPU times, and Xvfb measures a software rasteriser

## Observation
- The first GPU numbers came from Xvfb (software llvmpipe) on a display-less host with an RTX 3080 Ti, and from a window on turd1's composited desktop.
- A display-less Linux host renders (the chunk-light spike's EGL path, at commit 06f11ca) on its GPU through an EGL device display (EGL_EXT_platform_device) and a surfaceless core context; glvnd's libGL dispatches to it, so a sokol GL client swaps only its environment and swapchain.
- A window on a composited desktop is vsync-paced and its GPU times are inflated: turd1's camera pass read 7.6 ms windowed and 1.29 ms headless.

## Why it matters
Measurements that depend on the desktop or a software rasteriser mislead budget decisions by an order of magnitude. The client has no EGL path (D-CLC25LSXMEWM57O4); measured runs draw on the reference machine's real, awake display and are judged by their frame interval, with vsync off for throughput runs and the stamp naming renderer and render path (D-NBONQOCRU2UWE2FN). A number from a composited window is not comparable with one from a bare display.
