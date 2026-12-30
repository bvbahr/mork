---
created: 2026-12-28
---

# B-7F7MUNTXV7CETW2H A flashlight held close to a wall costs terrain more than its 7 ms

## Why
A flashlight before a dressed house cost terrain up to 11.2 ms of its 7 on rob1. Since task/beam-table the walk is
cheaper (D-MWGTGN6IT2ARCEVZ, with every view before and after): at 1.5 m, at 4.5 m and at the porch, the views this item asked for,
its p99 is 4.86, 5.63 and 5.76 ms at most with one flashlight. The first "1.5 m" figure here, about 11 ms, was a
friend's light from 11 m behind the camera, not one's own. Three views stay over 7 at p99:
- two flashlights at the porch, 7.58 (13.02 before)
- a friend's light from 11 m behind, the camera close to the wall, 7.02 (11.22 before)
- under a building's overhang, the body out of sight, 8.00 (10.34 before); with the body in the picture 6.91

## Done-when
- The whole frame is measured on the reference machine in both views, the friend's light from behind and the overhang, and holds its 14 ms at p99: then both stay as they are, by the owner's word (2026-12-30)
- A view that misses the 14 ms is made cheaper, or goes back to the owner; for the overhang that begins with why its ground is dear without any light

## Notes
- Of the three, only the porch had the owner's word when the ground went to main. The merge message of d8aeb9d69 says it of all three views, which is wrong (review 101:1).
- The porch with two flashlights is settled: the owner lets its 7.6 ms stay as long as the whole frame holds its 14 ms
  (2026-12-29, sheet graphics-limits; D-CBCY4M2MH23FPM7A), and in a large window it takes 9.80 at p99, terrain 7.62, on
  two visits alike (rob1, b97361fd0's code). That machine's desktop cut the window to 1920x1029.
- The overhang's floor: with empty hands terrain took 4.15 ms there, against about 2.6 at 4.5 m, at the porch and with
  the light behind (2026-12-28, before the cheaper walk). Why is not known. So the light has under 3 ms left there.
  Main is over there too: 7.30 at p99 with one's own light, where this ground took 7.80 then.
- To set up a view: `trial-slate-house` at midnight with no other actors, a flashlight in the spawn kit, run with
  `frame-unsynced`. The porch: spawn at voxels x -834, z 590, eye at (-416.75, 8.6, 294.5) m, target (-416.75, 9.1, 286).
  The overhang: on the plain trial ground, spawn at x -67, z -80, eye at (-33.25, 2.2, -39.75), target (-35, 2.2, -39.75);
  the body is out of sight with the spawn at x -62. A standing player faces +z, away from the porch, so a throwaway turns
  the beam: 0x8000 is added to the yaw given to `Beam::new`, on the client in `core/src/replica/lights.rs` and on the
  server in `server/src/sim.rs`. Look at the picture before trusting the time.
- L-PHS43FAQOWGSQ7D2, L-VCKWO74LT757ZCNY and L-2FLNQGNOOXHDRXEO tell what has failed and what registers cost.
- 2026-12-30: the two views left are asked of the owner on the shelf's sheet drive-calls/2026-12-30-vehicles-and-light.ask.json,
  question two-more-lights. If the answer is yes, the whole frame is measured in both views first.
- Owner, 2026-12-30 (sheet vehicles-and-light, two-more-lights = both): both views may stay, if the whole frame holds its 14 ms there too, the same rule as at the porch. Not accepted until the whole frame is measured in both views; every other view keeps its limit.
