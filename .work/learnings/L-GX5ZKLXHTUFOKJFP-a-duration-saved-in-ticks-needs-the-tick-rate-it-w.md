---
date: 2026-12-26
read_if:
  - you add a count of ticks to the save, the wire or a report
  - you change the save's format
refs:
  - server/src/storage/codec.rs
---

# L-GX5ZKLXHTUFOKJFP A duration saved in ticks needs the tick rate it was counted at beside it

## Observation
The save kept how long a horde had waited and rested as counts of ticks, and nothing of the rate they were counted at. The tick rate is the server's own content and no part of what a save is held to, so a world opened at 60 ticks a second in place of 30 would have cut every rest and wait in half, and no later version could have told.

## Why it matters
A figure in a save, a message or a report that counts ticks is only a duration beside its rate. The format has to carry the rate before the first world is saved with it; afterwards it is lost.
