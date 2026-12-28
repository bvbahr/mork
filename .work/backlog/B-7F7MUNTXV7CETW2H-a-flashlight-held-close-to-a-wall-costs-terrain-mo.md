---
created: 2026-12-28
---

# B-7F7MUNTXV7CETW2H A flashlight held close to a wall costs terrain more than its 7 ms

## Why
A flashlight held about 1.5 m from a house costs terrain 10.8 ms of its 7 without any trim and 11.2 with trim drawn
first; two beams cost 19.7 without trim. At 4.5 m it is 6.3 without trim and 7.2 with. All on rob1 at 1280x720, midnight,
one visit each (task/roof-shape 2a1f6f373; the table is on the looks' shelf, `roof-shape/`). Cutting the walk to 2 moves,
a wrong picture, takes off about 5 ms close up. A pixel takes 10 moves there, on trim as on plain walls. The walk is on
main too, without the slants' part, but it isn't known whether main is over 7 as well.

## Done-when
- Terrain's GPU p99 on rob1 is under 7 ms with one flashlight 1.5 m and 4.5 m before the slate house and before its
  porch, before the new looks go to main; two beams are timed and their figure is put to the owner if it stays over.
- The light checks still pass: the walk agrees with the sim's as before.

## Notes
- First time a plain wall filling the view at 1.5 m on origin/main, building-plans and roof-shape. That also tells what
  the slants' part (`beam_slant`, `beam_passes`) adds for pixels that never meet a slant.
- To try as a throwaway: per beam and frame, the distance from the eye within which its whole cone holds no shut voxel,
  found on the CPU from the box; the shader starts the walk there. Close up nearly every move should lie in that clear
  part. The start voxel must be the one the walk from the eye would be in, ties included, or the picture and the sim part.
- Then the cost of a move. L-PHS43FAQOWGSQ7D2 and L-VCKWO74LT757ZCNY tell what has failed.
- The porch's side is over too: with one flashlight terrain's mean / p99 there is 8.07 / 8.19 ms with trim drawn first,
  7.48 / 7.67 without any trim (rob1, 1280x720, midnight, one visit each, 2026-12-28). To set it up: the set
  `trial-slate-house` at midnight with no other actors, a flashlight in the spawn kit, the player's spawn at voxels
  x -834, z 590, eye at (-416.75, 8.6, 294.5) m, target (-416.75, 9.1, 286), run with `frame-unsynced`. A standing player
  faces +z, away from the porch, so a throwaway turns the beam: 0x8000 is added to the yaw given to `Beam::new`, on the
  client in `core/src/replica/lights.rs` and on the server in `server/src/sim.rs`. Look at the picture before trusting
  the time: with the beam turned away the view costs 2.9 ms.
