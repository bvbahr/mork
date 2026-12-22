---
created: 2026-12-22
---

# B-GWNAJL6NKJ2Y5MVC perf: the terrain upload takes twice as long in the near crowd view, unexplained

## Why
In the crowd bench with the horde around the eye, the terrain upload has about twice the p50 of the far framing, though both draw the same world and the crowd is no terrain. Nobody knows why, and no limit is broken.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
perf. Found by task/near-crowd (1643a26c) on the reference machine; the runs are crowd-d256 and crowd-d256-near. The eye stands elsewhere and looks elsewhere in the near framing, so a different set of chunks is a candidate cause.
