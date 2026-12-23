---
date: 2026-12-23
read_if:
  - you check a crowd or frame run without a GPU
  - a crowd run ends before its measured window
refs:
  - tools/harness/src/frame_gates.rs
---

# L-RCXJZ33ROASNA4IG The crowd's frame runs outlast the visit's time limit under software rendering on a busy host

## Observation
On the build host with software rendering, the crowd runs reached the visit's limit of 30 seconds while other builds ran, and passed when it was quieter. `harness run` also draws the compiled content, not the source files, so a change of content shows only after it is compiled.

## Why it matters
A run cut short there says nothing of the gates. Its gates can be checked on such a host, its times cannot.
