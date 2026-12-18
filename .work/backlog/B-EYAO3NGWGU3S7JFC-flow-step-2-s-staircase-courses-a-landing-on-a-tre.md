---
created: 2026-12-17
---

# B-EYAO3NGWGU3S7JFC The movement proof climbs a straight flight in all four facings

## Why
The movement proof walks a straight flight of stairs only towards +x and its turning staircase is three voxels wide, so the other facings of a straight flight and a two-wide turning one are proved only by the Arena courses' arrival, not edge by edge.

## Done-when
- The movement proof's straight and turning two-wide flights climb in all four facings (`server/src/nav/tests/proof.rs`).

## Notes
refs: server/src/sim/staircase.rs, server/src/nav/tests/proof.rs
- flow finalize: also takes the movement proof's other facings of a straight flight, up and down (Harvest backlog of step 1a)
