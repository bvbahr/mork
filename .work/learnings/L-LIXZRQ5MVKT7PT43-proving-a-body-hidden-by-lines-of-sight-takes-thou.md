---
date: 2026-12-26
read_if:
  - you want something to happen only where no player can see it
refs:
  - server/src/sim/herds/unfold.rs#step_herds
---

# L-LIXZRQ5MVKT7PT43 Proving a body hidden by lines of sight takes thousands of reads and is still no proof

## Observation
Reckoned for the hordes on 2026-12-25: one line of sight of 96 m crosses some 240 voxels, and a body needs about fifteen lines to stand for it. That is about 3,700 reads for one body and one player, and 7,200 at the farthest corner, against the 500 reads the hordes have in a tick.

## Why it matters
Lines sample, they do not prove: a window or a gap between two of them shows what they called hidden. Where something must not be seen, a rule on distance or on what the client is told is cheaper and certain.
