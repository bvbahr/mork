---
created: 2026-12-28
---

# B-7F7MUNTXV7CETW2H A flashlight held close to a wall costs terrain more than its 7 ms

## Why
Terrain has 7 ms of the GPU on rob1, and one flashlight before a house takes more. p99 at 1280x720 and midnight, the slate
house, task/building-plans 4c1cb05dd, one or two visits each:
- own light: 4.65 ms at 1.5 m, 7.30 at 4.5 m, 8.19 at the porch;
- a light 11 m behind the camera, as a friend's: 11.19. The figure of about 11 ms "at 1.5 m" told before was this case;
- own light under a building's overhang: 7.80, and origin/main takes 7.30 there. So main is over too.

Two beams took 19.7 ms before the trim was drawn first; they are to be timed again.

## Done-when
- Terrain's GPU p99 on rob1 is under 7 ms with one flashlight 1.5 m and 4.5 m before the slate house and before its
  porch, before the new looks go to main; two beams are timed and their figure is put to the owner if it stays over.
- The light checks still pass: the walk agrees with the sim's as before.

## Notes
- A plain wall that fills the view was given up: a light hung there never became a beam. The overhang is the pair with main.
- Without the slants' part of the walk, a wrong picture: 4.50, 6.33, 7.42, 10.07 and 7.61, in the order above.
- Tried as a throwaway (2026-12-28): the walk starts where its direction's clear part ends, from a table over directions.
  The four house pictures are the same to the pixel. A table made with the beam's box, along the world's axes: 5.18, 6.58,
  6.85 and 7.86, the overhang 7.78; about 2 ms more for a box's job, nothing per frame. A 16x16 table made anew for each look:
  4.78, 5.95, 6.08 and 6.91; about 0.25 ms of the main thread a beam and frame. One clear distance for the whole cone
  saves only 12 to 42 % of the moves, as the cone's lower edge soon meets the ground.
- The first of the two tables is the one to build, once it is known why the overhang gains nothing by it.
- Then the cost of a move. L-PHS43FAQOWGSQ7D2 and L-VCKWO74LT757ZCNY tell what has failed.
- To set the porch's view up: the set
  `trial-slate-house` at midnight with no other actors, a flashlight in the spawn kit, the player's spawn at voxels
  x -834, z 590, eye at (-416.75, 8.6, 294.5) m, target (-416.75, 9.1, 286), run with `frame-unsynced`. A standing player
  faces +z, away from the porch, so a throwaway turns the beam: 0x8000 is added to the yaw given to `Beam::new`, on the
  client in `core/src/replica/lights.rs` and on the server in `server/src/sim.rs`. Look at the picture before trusting
  the time: with the beam turned away the view costs 2.9 ms.
