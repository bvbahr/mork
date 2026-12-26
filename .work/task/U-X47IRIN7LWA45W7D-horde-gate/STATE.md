---
phase: finalize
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
Nothing left: every criterion is met by the Evidence below.

## Evidence
- On the reference machine (rob1, governor performance, others at most 0.1 %, 33686cb02 = the branch with main joined in; each run alone; gpc21:/scratch/agent1/mork/d13c8cf39f16/deploy/U-X47IRIN7LWA45W7D-gate-*). The limits were written before the first run. L512 with 504 live, eight players and 2,048 folded in 16 hordes, none coming out: tick CPU p99 2,079 of 8,000 µs over 1,000 ticks, the hordes' part 55 of 100 µs, no missed tick.
- The group of its own there (MORK_WORLD_ALONE=hordes, 371 s, no failed check). 1,120 ticks that brought zombies out with at least 424 live, up to 504: tick CPU p99 1,997 of 8,000 µs, the hordes' part 137 of 500. 1,200 ticks that read their ground, 500 reads each, and refused every spot: 1,817 and 335 µs.
- Over a real link, same run: 352 zombies seen each way, the nearest first sight 95.7 m on a clean link and 92.7 m at 100 ms with 2 % lost, none under 91; two players from opposite sides 95.8 m each; 128 zombies came out after a join, none within the joined player's 96 m; a full table lets the next one out on the first tick its place is free. Killed while zombies came out and folded, the server came back with the 504 live and 1,416 folded of its last save, 1,920 in 48 hordes.
- Gates on 33686cb02: check 27 s and 7 s warm, analysis 13 s; the counted suite on the measuring host 139 s of 158 (governor performance, others 2.8 %). Its reviews ended with nothing open; what the first compile and runs changed after them was only where the scene finds its ground (d5cbb5c90, eb223682d, 9fddc68fb, f2a825515, read by the lead).
- On main as 318951ee5, its code equal to 33686cb02's; main's CI run 51942068460 is green.

## Harvest
- [x] learning: a load test's judge reads what the server wrote down (L-A6Q3EPAB6T55TS2G)
- [x] perf: stated under slice/hordes' Harvest
