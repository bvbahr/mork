---
date: 2026-12-14
read_if:
  - a client-window script or test is slow, or you choose the content set for one
  - you add a window test that only needs the UI or a few chunks
refs:
  - tools/harness/src/run/window_ui.rs#phase_trusted
  - client/src/visit.c
---

# L-BYCWSZLDV5GKW3NJ A window test that waits to be playable at a full view distance waits for the whole view to stream

## Observation
A visit counts as playable only once its whole view distance is resident. With the base content that is about fourteen thousand chunks, and under a software renderer the wait was most of a window test's run: the UI window test spent about 25 s of its 31 s on the measuring host waiting for ground it never looked at.

## Why it matters
A window test that checks the UI, trust or devtools needs few chunks, so it runs on a short view distance; full-view streaming and rendering stay covered by the viewer test and the sky scenarios. This stops being true if a visit becomes playable before its whole view is in.
