---
date: 2026-12-08
read_if:
  - you measure the GPU's cost of a view on rob1
  - a frame run's GPU time drops after a change that slows joining
refs:
  - scripts/frame.sh
---

# L-CXZSX7O7KT4JLZLZ A slow join hides GPU cost, because the heaviest view never finishes loading inside the run

## Observation
In fit's frame runs on rob1, terrain GPU time read lower whenever joining was slow: the far view was still loading when the run moved on, so fewer pages were drawn than the view holds once loaded. The cost showed in full only once join was fast enough for every view to fill before it was measured.

## Why it matters
A GPU figure is only the view's cost if the view was whole when it was taken: check the view's held and meshed counts beside the GPU time, and treat a GPU gain that comes with a slower join as suspect.
