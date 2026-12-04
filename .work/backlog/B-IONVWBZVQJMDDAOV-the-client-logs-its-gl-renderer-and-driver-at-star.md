---
created: 2026-12-04
priority: '2'
---

# B-IONVWBZVQJMDDAOV The client logs its GL renderer and driver at start

## Why
perf. A run's log should say which GPU drew it; on rob1 the display runs on the iGPU and only DRI_PRIME=1 puts the client on the Radeon (see the rob1 learning), and nothing records which one a measurement used.

## Notes
From deploy-rob1 (U-UWXOCE2NIZRQNM4X). Log GL_RENDERER, GL_VERSION and the driver once at start, in every client variant that opens a context; the deploy's console log then carries it.
