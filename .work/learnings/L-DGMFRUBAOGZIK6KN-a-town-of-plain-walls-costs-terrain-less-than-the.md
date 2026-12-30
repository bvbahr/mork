---
date: 2026-12-25
read_if:
  - you budget or design buildings, towns or their density
  - you predict terrain's GPU cost from a standing view
refs:
  - client/src/terrain_cull.c#terrain_cull_list
---

# L-DGMFRUBAOGZIK6KN A town of plain walls costs terrain less than the hills do, and walking it more than its runs tell

## Observation
72 block buildings with their rooms on flat ground took terrain and sky at most 3.97 ms p99 on the reference machine in the shipped view, where hills took 6.72 then (trial/town-cost, U-WB2EKVRLZREYLTEB). Standing in the street, the cost lies within 0.25 ms of what L-GD2FKL5WRNUN7H5R's line gives for the runs drawn. Walking through the middle took 1.5 to 1.7 times the standing view, with about as many runs at the peak.

Leaving out the rooms beyond 48 m saved 0.53 ms standing and 0.26 walking. Half the buildings saved 0.83 walking.

## Why it matters
Whole walls merge into few faces, so how many buildings stand is not what the frame lacks room for. What breaks walls into small faces, trim and cracks and slopes, is. A town judged by standing still looks cheaper than it plays.
