---
date: 2026-12-11
read_if:
  - measuring what submit or the workers' queue cost
  - reading a limits trial's pump figures
refs:
  - client/src/measure.c#measure_frame_end
---

# L-YG7PPZD42HTXSBIM A limits trial's measured window holds no worker jobs

## Observation
A limits trial's measured window opens once the view is whole, so it holds no worker jobs: no run of the view trial on the reference machine had one inside its window (task/queue-counters).

## Why it matters
The window's pump figures cannot show what `submit` or the workers' queue cost; that cost lands before the window opens, in the join and the fill up to `measure-open`, so it is measured there.
