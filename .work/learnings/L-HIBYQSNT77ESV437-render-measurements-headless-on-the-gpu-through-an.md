---
date: 2026-12-04
read_if:
  - you measure frame or GPU times
  - you run a client on a host without a display
refs:
  - scripts/stamp.sh
---

# L-HIBYQSNT77ESV437 Render measurements headless on the GPU through an EGL device display; a window's numbers measure the desktop

## Observation
- The first GPU numbers came from Xvfb (software llvmpipe) on a display-less host with an RTX 3080 Ti, and from a window on turd1's composited desktop.
- A display-less Linux host renders (the chunk-light spike's EGL path, at commit 06f11ca) on its GPU through an EGL device display (EGL_EXT_platform_device) and a surfaceless core context; glvnd's libGL dispatches to it, so a sokol GL client swaps only its environment and swapchain.
- A window on a composited desktop is vsync-paced and its GPU times are inflated: turd1's camera pass read 7.6 ms windowed and 1.29 ms headless.

## Why it matters
Measurements that depend on the desktop or a software rasteriser mislead budget decisions by an order of magnitude, so frame runs go headless wherever a hardware device exists, Xvfb is only a fallback for hosts without a GPU, and every report names its renderer and render path.
