---
created: 2026-12-30
---

# B-D7GWINOID3YRTAQA A flashlight's beam gets a sharp crest wrong: a dark patch, and light through it

## Why
On natural ground the box that a flashlight's beam is drawn from (`lay_faceted`, `core/src/world/cone.rs`) knows whole voxels only, and gets sharp crests wrong in two ways:

1. A dark patch of about half a metre stays on a crest with a side steeper than 45°. An exposed voxel that the ground fills in part is sealed when a face it shares lies wholly underground and the voxel past that face is empty by nature.
2. The light shines through the crest of a sharp ridge, up to a good half metre under its top. A facet that looks away from the light isn't told apart either, so a thin crest can be lit from behind.

The first draws ground darker than the sim has it, against D-DN5S2O3ILYK6OQWP.

## Done-when
- The crest below is lit on both sides as far as the sim lights it, in a test
- A tunnel's wall and a dug bore still stop the light, in the same test
- A flashlight behind a sharp ridge doesn't light its far side, or the owner has accepted it from a picture

## Notes
- The case, from the review: surface height `6 + (x-8)/16 + 1.125(z-8)` for `z <= 8` and `6 + (x-8)/16 - 0.375(z-8)` past it. Voxel [8,5,8] is filled in part, its neighbour [8,5,7] is empty by nature, and their shared face is buried.
- What doesn't work: letting every neighbour that is empty by nature stay open. The map's tunnels are carved in the ground's depth and carry no mark, so their walls would open too. A bore and the open sky beside a crest look the same to one voxel; telling them apart takes the bore's own shape or a mark.
- Read in the code on 2026-12-30 (main, ce7f8a95c): the rule of point 1 is as it was. Neither point has a picture from main.
- B-ICXWFGD3AWBXNLRP is the like fault of a carried lamp shut in a hollow.
