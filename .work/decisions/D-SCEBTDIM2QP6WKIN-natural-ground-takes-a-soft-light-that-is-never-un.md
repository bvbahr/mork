---
status: accepted
importance: structural
date: 2026-12-28
read_if:
  - you change how natural ground is lit or cut into facets
  - a lamp's light looks jagged, blotchy or too wide on open ground
  - a mesh job near a lamp takes too long
  - you change how a lamp in the hand lights the ground
refs:
  - core/src/world/mesh/facets/ground_light.rs#GroundLight
  - core/src/world/mesh/facets.rs#blends_too_dark
  - core/src/replica/check.rs#EDGE_LEVELS
  - client/src/terrain.c#ground_level
  - core/src/world/mesh/tests/faceted/hand_light.rs
---

# D-SCEBTDIM2QP6WKIN Natural ground takes a soft light that is never under the sim's and may run two voxels ahead of it

## Context
Natural ground is drawn in facets of up to 4 voxels a side, and light was blended over each between its corners. The sim's light falls a level a voxel, so the middle of such a facet was drawn darker than the sim: by up to a level along walls, by up to 2.1 round a lamp (61,593, 66,504 and 33,787 pixels in the three views of `wood-light-lamp`). D-DN5S2O3ILYK6OQWP allows brighter, never darker.

## Decision
The soft way:
- A cell of natural ground whose blend would fall under the light of a voxel in it is meshed by voxel, as cells beside built voxels are.
- A voxel the ground itself shuts is seen in the light over it, by the ground in it and by a wall's face that looks into it.
- A corner within 3/8 of a voxel of a voxel's side counts as on it, and takes the light of both voxels.
- The corners of natural ground take a small average of the light over the ground around them, never under the sim's own there (`core/src/world/mesh/facets/ground_light.rs`). It spreads over open ground only: not through a wall or a shut door, not past a shut corner or back up behind a wall's end, at most four steps, and not over a drop. A wall and a roof go by the same rule as the floor, so that one light is at a point where they meet: with the walls left to the old rule the real map's road tunnel had a line on its wall by moonlight, up to 2 levels. Ground that leans out is seen from below, so it asks for the voxels under a point where other ground asks for those over it. At ground that faces down the light is never under that over the point's own voxel either, and that light counts for no other voxel at the point, so none comes through a crust. In that tunnel 62 pairs of corners at one point are still a level or two apart (1,170 before, by up to 4), where a crust is thin.
- The picture may so run ahead of the sim by about two voxels. That was counted over 37 scenes and is no proof of a bound: three, four and five voxels past the sim's last lit one the most light drawn was 1.5, 0.75 and 0.13 of a level. The old facets had 0.75 and 0.25 at three and four. It comes from facets that reach across; splitting those was not tried or priced.

A lamp in the hand (the shader works its light out at each pixel; the four ways below are the baked light's):
- A light's grid says 0 of a voxel the ground shuts. The ground took that 0 wherever it ended in such a voxel, so it was dark in strips by its height, up to the lamp's whole level under the sim. Now a shut voxel takes the level over it, and between two layers the light goes over by the ground's height.
- Every facet of natural ground reads the columns round its point, whichever way it faces, near and far.
- Of two layers the lower one's level counts in a column only where it is at most one over the upper one's, as it is wherever light goes from one to the other; the point's own column always counts where the point lies in that layer and is looked at from a hair over it. Otherwise a roof is between, and it may be the ground itself: without this a lamp in a tunnel lit the ground on top, by up to 9 levels more than a flat face there gets.
- Ground that leans out goes by voxel and plane, as what is over it is behind it. Each voxel has one level, whatever point asks: one the facet's plane goes through has the sim's for ground in it, its own or, where that is dark, the one over it; one before the plane has its own; one behind it has none. "Through" is held 1/128 of a voxel wide and fades out over 1/32 more, so that rounding tells no two pixels apart. By the rule of a block's face such ground was black in places, and by columns turned over it came out darker than the sim at a lip, with steps at the voxels' edges. Digging makes next to no such ground: of 146,000 facets after about 67,500 voxels were dug as holes, fins and undercuts in 42 places, 4 lean out. The real map's road tunnel has 4,057 of 24,297.
- Whichever way the ground leans, it is lit by no more than twice the brightest voxel before the plane or, if that is more, the sim's level for the point. So a lamp in a tunnel under one voxel of ground lights nothing outside; it lit the hill by up to 13 levels. A lit hollow of one voxel beside a crease is left (B-ICXWFGD3AWBXNLRP).
- A block's face has a strip over the ground, up to the next voxel, whose light is in the voxel the ground shuts. It was drawn dark by up to 6.7 levels. Such a face is now lit from the voxel over the shut one where that is lit, which is the strip's own light in the sim. It holds near and far: a far chunk has the same cut faces, which the joiner passes on as they are (D-CBKJF3XGFVBKONXB). The mesher marks the face as cut by the ground; no vertex or page format changed.
- On steep ground and in hollows the ground shuts the voxel over its own too. A column takes the light one further up where the plane of the facet passes over that voxel's middle, by which the ground fills it.
- The plane does not know what is built. Where the point's own column has a dark voxel that the plane leaves open, under one lit past a level, a floor is there, and no column looks further up.

## Why
Four ways were built and counted. A step is the largest one between neighbouring pixels of one surface of ground in the lamp's views, in levels past what light loses on its way; it was 0.99 before any cure. A mesh job is a changed chunk's at a lone lamp on open ground, against the job before any cure.
- Lift only (a shut voxel lit from over it): not a triangle more, but 47,251, 60,578 and 32,832 pixels stay darker in the lamp's views.
- Hard (lift, and cells meshed by voxel): no more than a pixel darker. The step is 1.86 and a jagged edge shows on the slope. The mesh job takes 1.3 times as long.
- Hard with the corners cured (the 3/8 of a voxel): no pixel darker, and the step is 0.55. The jagged edge had come from corners a hair apart that were lit two levels apart, not from the lack of an average. But the slope shows light and dark blotches the old picture did not have. Its mesh job was not measured; the cure adds next to nothing to the hard way's work.
- Soft (that, and the average): no pixel darker, the step is 0.47, and the light fades evenly. It is chosen for that evenness. The dearest: a changed chunk's mesh job takes 1.60 times as long at the lamp and 1.74 for the lamp's own chunk (959 to 1,671 us); the table under the four ways has the other places. A lamp is seen 2 to 4 ms later at the 99th percentile.

The steps, and the darker pixels of the last two ways, were counted with everything in place. The darker pixels of the first two and the hard way's mesh job are from before the corners' cure and before the branch joined task/client-slots and task/old-store-goes. The lamp's delay is from after the first of these joins and before the cure. The soft way's mesh jobs are of the branch as it was merged, ea229721e, against the task/building-plans it was joined to, 593fa6ea5:

| place | chunks that change | triangles there | mesh job there, us | mesh job over all chunks, us |
|---|---|---|---|---|
| village | 2 of 141 | 1,372 to 2,124 | 855 to 1,204, x1.41 | 860 to 892, x1.04 |
| the town's street | 14 of 173 | 7,952 to 10,844 | 863 to 1,126, x1.30 | 1,007 to 1,069, x1.06 |
| a lone lamp on open ground | 4 of 15 | 2,174 to 3,318 | 890 to 1,420, x1.60 | 818 to 1,005, x1.23 |
| open ground, no lamp | 0 of 15 | | | 785 to 805, x1.03 |
| crags | 0 of 63 | | | 814 to 835, x1.03 |
| a lamp in the crags | 4 of 19 | 2,214 to 3,006 | 964 to 1,394, x1.45 | 863 to 1,009, x1.17 |
| the real map's road tunnel | 18 of 39 | 13,704 to 21,764 | 981 to 1,369, x1.40 | 851 to 1,028, x1.21 |
| a lamp in that tunnel | 9 of 16 | 6,518 to 9,878 | 957 to 1,330, x1.39 | 868 to 1,082, x1.25 |

Each is the mean of each chunk's least time, before to after, over three visits a side by turns on an idle deb19, its CPU governor at performance (2026-12-29); the ratios of single visits differ by 0.04 at most. The dearest chunk is the lamp's own in the tunnel, 1,165 to 1,970 us, but for the street's dearest, 2,740 to 2,826. On deb15 at powersave the ratios came out 0 to 0.03 higher. Triangles leave out trim, which is the same on both sides.

The tunnel grows most, as its walls and roof are meshed by voxel where a blend would be too dark. Its largest chunk goes from 10 to 20 pages of 64 faces, no more than the village's largest (20) and under the street's (42). A column of three chunks holds 11.8 pages on average there, where it held 8.7, and 33 at the most; the street's fullest holds 53, as before. The client's pool has 72 a column near by (`mesh_pages_per_column` in `content/local/client.ts`).

The lamp in the hand, against a lamp of level 13 over slopes at each height in a voxel (levels):

| | before | A: the shut voxel's rule alone | B: and blended over the height, further up where the ground's own column is lit | C: B, through floors |
|---|---|---|---|---|
| most under the sim, up to 45 degrees | 10 | 0 | 0 | 0 |
| largest step in the light, 1:4 | 0.5 | 0.2 | 0.2 | 0.05 |
| 1:2 | 8.7 | 0.97 | 0.24 | 0.06 |
| 3:4 | 10.1 | 1.92 | 0.62 | 0.10 |
| over 45 degrees | 9.1 | 4.4 | 3.8 | 0.6 |
| step at the light's rim, up to 45 degrees | 9.9 | 1.9 | 1.9 | 0.05 |
| brightest behind a wall one high | 9 | 11 | 11 | 11 |
| behind one two high | 7 | 7 to 8 | 8.5 to 9.8 | as B |
| under a floor lying on the ground | 0 | 0 | 0 | 6.5 to 11.4 |

B with the facet's plane is built. B alone was over the step of three quarters in 427 of 736 cases (slopes over both axes up to 60 degrees, eight heights in the voxel), the worst 3.1, and left dark holes in hollows. With the plane, in the same cases and none of them under the sim:
- The largest step is 0.52, but for one of 0.95 at 14:8 by 1:8, which is 60 degrees. At the light's rim it is 1.0 at most. Far ground gave the same when it was still drawn in cells of 2 and 4 voxels; it now has the near ground's own facets.
- Over a ridge 0.47, in a valley 0.21, on a hilltop 0.52. The plane does not know the ground past a crease: a pit one voxel wide keeps a step of up to 2.2 at its bottom with sides up to 45 degrees (20 of 352 pits), up to 4.4 with steeper ones (7.5 without the plane), and a bend or a saddle of 45 degrees and more up to 1.9.
- Behind walls one, two and nine high, on slopes and in hollows, nothing is brighter than the light that comes over them.
- Light can show through a floor here: under a level floor on a slope, in two places. At the end of the lamp's reach it is less than two levels (1.84), as a voxel over the floor lit by one level is no sign of a floor. And in the strip where the ground runs up into the floor, under half a voxel wide, it can be the whole light; in pictures at the game's size it was seen as single pixels at most. To take the first as a sign of a floor too makes steps of 0.83 on slopes up to 45 degrees along each axis, 1.3 past that and 2.2 at the rim.

What it takes of the reference machine's GPU for terrain (mean, us), against task/building-plans at fef22ac1e with that branch joined. The first form is 849aeb675, "dearest" is c66e015b4, where every rule above was in and the shader held its voxels in arrays; "built" is c0b88ac31, and "mended" has the mend of 45e29c5fe too. The parent is cc4cee8ee. All are of code from before the join of 3cc283f9a, as the joins since then change no shader and no mesher. A view taken more than once has each figure, in the order they were taken.

| view by night | parent | first form | dearest | built | mended |
|---|---|---|---|---|---|
| ten glowsticks in one spot, an open slope | 2,274, 2,278 | 3,772 | 4,703 | 4,058 | 4,041 |
| one glowstick there | 2,111 | 3,145 | 3,818 | 2,384 | |
| nothing carried there | 1,085 | 1,119 | | | |
| a wall's foot by a glowstick | 3,877 | 4,941 | | | |
| a porch, a glowstick and a flashlight | 9,057, 9,063 | | 11,325 | 8,897 | 8,890 |
| the porch, a glowstick alone | 3,477 | | 4,332 | 3,800 | |
| the porch, a flashlight alone | 8,176, 8,066, 7,965, 7,944 | | 8,097 | 8,479, 8,653 | 8,165, 8,209 |
| a wood, a glowstick | 3,870 | | 5,821 | 3,942 | |
| the wood, nothing carried | 3,807 | | 3,824 | | |

One commit gives figures up to 0.2 ms apart from visit to visit.

The dearest form cost far more than what its pixels ran. It held 256 vector registers, and the card keeps room for those in every pixel of terrain, so it worked on one group of pixels a SIMD where the parent had three. L-2FLNQGNOOXHDRXEO has the numbers and how to look at them without the card. The form built goes through the nine columns one by one, works out what a kind of face needs in that kind's branch, and packs the levels before the loop. Its light is that of the form before, to the last bit, at 79 million random points.

And a light that can add nothing at a pixel is passed over there. A light's level falls by one a voxel at least, so the most that a lit voxel's level and its way from the light come to, the grid's peak, bounds what the light can draw at any distance. The client finds it with the reach. Ground's blend is nearer the light than the point by 2.5 voxels at most, and no less than 3 is taken where some of its voxels are past the light's end, at 0 and not under it. 70 million lit points were drawn and none over the bound; lowered by a tenth of a level it is broken 198 times.

The coordinator accepted 1.31 ms more with ten glowsticks and about 1.0 with one for an early form, over a mark of 1.2: terrain stays near half of its 7 ms, and nothing is darker than the sim. The form built costs more than that with ten, and 0.3 with one.

Limits the lead set for the form built, over the parent, and what was measured:
- Ten glowsticks in one spot: the limit was 1.5 ms and 1.78 was measured, so it was not within the limit. The lead raised it to 2.0, with terrain under 4.5 ms in all, knowingly and for this view only: 4.06 ms leaves 2.9 of terrain's 7, ten sticks in one spot is more than the 8 players mork is sized for carry, and the porch, where time is short, is within its own limit. The 1.5 was the lead's guard, not the owner's budget. The second pair, on the mended form, gave 1.76.
- The porch with both: the parent's 9,057 or within 0.1. Measured 0.16 under, and 0.17 under in the second pair.
- The wood with a glowstick: 0.3. Measured 0.07.
- A flashlight alone: 0.15 was set. The form built was 0.59 over in one turn (8,066 to 8,653), at the same 56 registers and four groups. To pass a light over, the stage has to know the hues of the sky and of the blocks' light first, and it worked them out at every pixel as soon as there was a beam or a light; the parent does it only where one of them lights. Now every pixel asks for them only while there is a carried light. Then it was 0.20 over in one turn (7,965 to 8,165), with a stage that is the parent's but for 8 bytes less, and 0.27 over in a second (7,944 to 8,209). So it is over the 0.15 still, in both. The lead takes up to 0.3, as the question was why it cost more and the reason found is mended. What is left has no cause that was shown. The mesh is a suspicion: this branch draws strips along walls that the parent does not. The same shader on the parent's mesh would tell.

What is left with ten sticks is reads of light: B-PAWJ5FXGNFK4BY7V.

C lights the ground through a floor that lies on it. What B adds behind a wall two high is light that comes over the wall.

Not built: brighter corners on the wide facets smear a lamp's light over 4 voxels and leave seams between cells; light read by the fragment stage costs 4 KB a chunk, a change of the page format and up to 8 reads a pixel on all ground, lit or not.

Ways to count the layer under were swept over the same slopes, and none goes under the sim. To count it only under a lit voxel, or only where the facet's plane leaves the middle of the voxel under open, makes steps of 0.64. The one built, which counts a last level too, has the steps of counting it always, to the last figure, and lights ground over a roof no more than a flat face there.

Both rules were swept over 800 random slopes and 800 grounds that lean out, each with one to three things built or dug and a lamp within three voxels of one; 21 to 24 million points a side, points that nothing open can see left out. Before is the parent, task/building-plans; the largest is in brackets, in levels.

| a lamp in the hand | slopes, before | slopes, now | leans out, before | leans out, now |
|---|---|---|---|---|
| under the sim | 22.4% | 0 | 0.16% | 0 |
| lit a level or more, the sim none within a voxel | 0 | 0.0003% (1.01) | 0 | 0 |
| steps past 3 levels | 0.87% (13.0) | 0.0009% (9.6) | 0.58% (13.0) | 0.0019% (11.9) |

| placed light | slopes, before | slopes, now | leans out, before | leans out, now |
|---|---|---|---|---|
| under the sim | 20.0% (9.6) | 0 | 8.1% (4.8) | 0 |
| lit a level or more, the sim none within a voxel | 0.023% (5.6) | 0.20% (4.9) | 0.11% (8.6) | 0.15% (8.0) |
| steps past 3 levels | 0.0002% (7.3) | 0.0013% (10.0) | 0.0002% (9.0) | 0.0043% (8.9) |

Placed light is worse than before in its steps and in its points lit where the sim has none. The rule the coordinator had set for such a case said to mend it. It is left all the same: the owner has decided that darker is never allowed and brighter is (D-DN5S2O3ILYK6OQWP), and the only way found to fewer steps, one light for both sides of a voxel's border, lets a lamp shine through a crust and past a shut corner. The points lit where the sim has none are the soft light reaching a second voxel over open ground: none got there only through something solid. It is B-24LXRSG5IEED24PO.

## Consequences
- A lamp in the hand lights ground past a shut corner, where two walls meet and the sim has 0: 10.5 levels by the ground's rule and by the rule of every flat face alike. So it is older than this and is left (B-2Y464UAWBTDR4EX2).
- The way back, if the mesh job or the two voxels ever hurt, is the hard way with its corners cured: let `GroundLight::find` give the light of the voxels that touch the point (`touching`) and take out `around`, `soft`, `REACH`, `MOST_STEP` and `UNSPREAD`. The test of the patch's reach goes with them. The blotches come back.
- The rules for voxels and planes don't know what a point can be seen from, so a light over a roof that meets a hillside can show under it. It is B-BPUKDNSCZLI2QSBB.
- A baked step inside a flashlight's cone is not looked for by the light check. Views without a flashlight cover it. It is B-EW3FJFOX5AFZKPME.
- Triangles grow by 1 to 2 % in the village and the street, by about 1,100 round a lamp on open ground, and by 41 % in the chunks about the road tunnel's mouth. The town's street by night takes 0.08 ms more (four pairs of visits, 0.03 to 0.12) of the reference machine's GPU.
- A place at the rim of a lamp's light can look lit where the sim has it dark, by two voxels and a trace past them. Out of doors by night nobody sees it, as `night` in `content/packs/mork.day-cycle.ts` has a `sky_level` of 4: it is the darkest hour of the base game, and there is no weather. A mod may set it lower, down to 0, with a `sky_floor` no higher. Otherwise it shows on natural ground under a roof or in a cave. Perception goes by the sim, so a player there is harder to see than it looks, never easier.
- A floor on a slope that is put there without squaring off the ground under it shows a lamp's baked light at the top of the slope under it (the older rule does it too), and a thin black line at its joint. Nothing in the game builds so: a block placed by hand makes the ground under it whole (`plan_place_faceted` in `core/src/build.rs`), and a generated house fills the space under its slab, deck, chimney and steps down to the ground (`cell_low_ground_y` in `core/src/world/ground.rs`). Whatever sets blocks another way has to do the same.
- The light check fails on an edge too: a step of three quarters of a level or more.
- A lamp in the hand draws a level for the sim's 0 at its rim on a slope, in one step: the grid says 0 of a shut voxel and of a dark one alike. The night sky hides it out of doors; in a cave it shows faintly.
- The foot of a wall one voxel high is lit 2 levels more than before by a lamp in the hand behind it, as the shader can't tell a wall's shut voxel from the ground's own.
- The light check leaves ground a carried light is blended into out of its count of edges, so a green run is no proof there. The shader's mirror test holds the steps.
- The hand's fault never was on main: it came with the facets' own surface, 2787fb839 (2026-12-26).
