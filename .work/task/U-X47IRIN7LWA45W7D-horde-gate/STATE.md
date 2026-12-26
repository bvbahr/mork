---
phase: execute
parent: U-3UATDDE67HY2ODG7
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - On the reference machine the tick's CPU p99 is at most 8 ms with 504 live zombies, eight players and 2,048 hidden in hordes, over every tick of L512
  - The same bound holds over at least 1,000 ticks that brought a zombie out with the live table nearly full, and over at least 1,000 ticks that tried and refused every spot after reading its ground
  - End to end, a player who walks up to a horde first sees one of its zombies no nearer than 91 m, on a clean link and at 100 ms with 2 % lost, and no zombie comes out within the reach of a player who has just joined
  - A server killed while zombies come out and fold starts again with as many as its last save held
---

# task/horde-gate

## Purpose
The module's tests and its bench time the hordes by themselves. Whether a full server still keeps its tick with them, and whether a player at the end of a real link sees what the design says, only a whole server with players can tell. It is step 4 of slice/hordes, and closes it.

## Scope
In: the hordes' phases of the world scenario, and the end-to-end cases of the slice's DESIGN.md, "Tests". What the server has to record for them.
Out: other numbers for the hordes. A bound that breaks is a finding for the slice, and is not tuned away here.

## Context & constraints
- The bounds were written before the first run: 8 ms for the tick's p99 is the budget (D-CBCY4M2MH23FPM7A). For the hordes' own part 0.1 ms in L512 and 0.5 ms in the other two are the design's.
- The whole scenario takes long enough already (B-JWRV62M66PCGHE6V). So the two phases with hordes at work run by themselves, and only L512 gets its 2,048 in the whole one.

## Next
Written without compiling on top of task/horde-travel, then read by a reviewer, then compiled when the lead's compiling place is free.

## Evidence

## Harvest
