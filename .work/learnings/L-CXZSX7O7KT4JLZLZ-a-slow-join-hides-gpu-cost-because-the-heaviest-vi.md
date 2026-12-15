---
date: 2026-12-08
read_if:
  - you measure the GPU's cost of a viewpoint on the reference machine
  - a frame run's GPU time drops after a change that slows joining
refs:
  - tools/harness/src/run/frame_run.rs#FRAME
---

# L-CXZSX7O7KT4JLZLZ A slow join hides GPU cost, because the heaviest viewpoint never finishes loading inside the run

## Observation
In fit's frame runs on rob1, terrain GPU time read lower whenever joining was slow: the whole view distance was still loading when the run moved on, so fewer pages were drawn than the view distance holds once loaded. The cost showed in full only once join was fast enough for the view distance to fill before each viewpoint was measured.

## Why it matters
A GPU figure is only the viewpoint's cost if the view distance was whole when it was taken: check its held and meshed counts beside the GPU time, and treat a GPU gain that comes with a slower join as suspect.
