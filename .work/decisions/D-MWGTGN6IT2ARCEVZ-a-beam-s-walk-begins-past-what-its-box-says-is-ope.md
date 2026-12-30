---
status: accepted
importance: structural
date: 2026-12-29
read_if:
  - you change beam_clear, or how a pixel finds whether a flashlight reaches it
  - you change what a beam's box holds or how it is filled
  - terrain costs too much GPU in a flashlight's beam
refs:
  - client/src/beams.h#beam_clear
  - core/src/world/cone/ahead.rs
  - core/src/world/cone.rs#OpacityBox
---

# D-MWGTGN6IT2ARCEVZ A beam's walk begins past what its box says is open, and only pixels it would brighten walk it

## Context
Before a dressed house a flashlight cost terrain up to 11.2 ms of its 7 on the reference machine (B-7F7MUNTXV7CETW2H). Each pixel walks from the eye to its point through the beam's box, some 10 moves close up, and what is drawn may not be darker than the sim's own walk has it (D-YFHP4XFISQ2KNXGW). A walk with fewer moves draws a wrong picture, so the same walk had to cost less.

## Decision
- The box says, for each direction from its middle, how far it is open, in a table the cone job fills (`ahead`). A pixel's walk begins past that part where it is 4 voxels or longer, and a way that is open all along is lit without a walk.
- The walk is written for few registers. Its inner loop settles only what rounding cannot change, and hands the rest, a shut voxel, the end, a tie or nearly, to the sim's own step. The rules stand over `beam_clear`, and the core's tests hold a copy of every statement against the sim's walk.
- A pixel is walked only where the beam would be brighter in some colour than the sky, block and carried light already gathered there. It is exact: no limit under which a light is left out.
- A reciprocal that the card gives a place off is put right by a step, so that a tie goes the sim's way.

## Why
Terrain's GPU time on rob1, 1280x720, midnight, the flashlight in the hand of one who stands beside the camera but where said, one visit each, mean / the most its p99 can be, in ms, at 3cd2bdc4c and at its parent 8833a6990:

| view | now | before | pixels that differ |
|---|---|---|---|
| 1.5 m from the wall | 4.75 / 4.79 | 4.70 / 4.74 | 0 |
| the same again | 4.82 / 4.86 | 4.63 / 4.67 | 0 |
| 4.5 m | 5.53 / 5.63 | 7.23 / 7.35 | 0 |
| porch | 5.67 / 5.76 | 8.11 / 8.19 | 0 |
| a friend's light from 11 m behind, the camera close to the wall | 6.96 / 7.02 | 11.17 / 11.22 | 0 |
| under the overhang | 6.81 / 6.91 | 7.77 / 7.87 | 4,338, by the body |
| under the overhang, no body | 7.92 / 8.00 | 10.17 / 10.34 | 0 |
| porch, another player's glowstick | 6.22 / 6.27 | 8.36 / 8.42 | 1, by 6 of 255 |
| porch, two flashlights | 7.51 / 7.58 | 12.95 / 13.02 | 0 |
| lit horde | 6.09 / 6.21 | 6.67 / 6.91 | not compared |
| street by day, no beam | 3.38 and 3.32 | 3.34 and 3.32 | not compared |

Three of these are over the 7 ms:
- The friend's light from behind, by 0.02 at p99. The reciprocal's step costs 0.10 ms there and 0.05 at the porch, the means of three pairs. In the core's copy of the walk, with reciprocals a place off, 27,000 of 14.2 million walks near a tie went another way than the sim's, a little over half of them darker, without that step; with it none of 22.6 million.
- The overhang without the body. It was taken to compare pictures, as with the body in it two visits of one build differ too, by 3,699 pixels, which hid whether the walk changed any; it did not. But a player who looks up from there with the body out of sight can meet it.
- Two flashlights, which were outside the aim of one.

At 1.5 m nothing was won, and the picture costs 0.05 to 0.19 ms more than before. Part of it is the test of what is gathered already, which few pixels pass by there. Without and with it, mean: 1.5 m 4.59 and 4.76, again 4.58 and 4.69; overhang 6.64 and 6.32; 4.5 m 5.51 and 5.39; porch 5.69 and 5.48; the light from behind 6.94 and 6.72. It stays, as it takes most where terrain is nearest its limit.

The driver's own count gives every stage of terrain 84 registers or fewer and no spills. 84 is the most with which three groups of pixels run at once (L-2FLNQGNOOXHDRXEO); the stage with cracks and the one with ladders stand at 84.

## Consequences
- Filling a box costs a worker 0.5 to 0.8 ms where it cost 0.02 (deb15, governor on powersave). How boxes are asked for on new ground, and what players see of it, is in D-AHGQ7ATNXARUGNTS.
- A light is drawn from the last box until the next is there, so on the move it trails its holder: the own by up to 0.17 m, another's by up to 1.5 m while new ground is built.
- Whoever adds light code to terrain's stages checks the driver's registers: one more group of registers costs every pixel, with a beam or without.
