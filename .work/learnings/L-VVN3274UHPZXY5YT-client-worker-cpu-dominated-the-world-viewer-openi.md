---
date: 2026-12-12
read_if:
  - you attribute the world viewer join or its meshing tail
refs:
  - server/tests/support/world.rs#open
  - server/tests/support/world.rs#Viewer
  - core/src/workers.rs#Pool
---

# L-VVN3274UHPZXY5YT Client worker CPU dominated the world viewer opening

## Observation
In the reference machine's world runs at 0f3553ba the viewer's workers used about 99% of the CPU time available to them across the opening. Mesh jobs took 83% of that CPU. Connection and handshake took only tens of milliseconds.

## Why it matters
The full wait for meshes at this view distance left little room for a faster handshake to help. The worker sample includes the meshing tail, so it cannot tell how much cheaper meshes would shorten the budgeted join to held. A different worker count or view may shift the bottleneck.
