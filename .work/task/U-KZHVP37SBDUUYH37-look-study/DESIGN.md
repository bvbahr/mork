# Design

## Problem
mork's own art aims at Valheim's feel (D-CY5FH4CY3BX7P2ZV), but nobody had said what that feel is made of, what of it voxel ground can carry, or what it costs. A pipeline built before that is built on a guess.

The study put each part into the real client behind a switch of its own, on `task/look-study`, which is never merged. This document says what was learned and what to build. The owner's choices are on the sheet `look-study` on the shelf, and nothing here is settled until it is answered.

Answered 2026-12-23: the direction holds but the look must be grittier and perhaps pixelly, so a second round of frames comes first; distant ground keeps its steps, and anti-aliasing it is to be tried; models are built by code with UAL's skeleton tried first; the world becomes gentle with steep regions to find.

Changed the same day, in session: the grit is to come from faceted low-poly shapes in the manner of Deep Rock Galactic, with toned-down colours, and not from texture or pixels. The air and light found below stay. Round two draws it in a warm and a cold version. What this document says of surfaces, grass, smoothed slopes and figures is round one's until that round is judged.

Two views matter below, and every figure says which it is at:
- **the shipped view**, 128 m by 96 m, coarse ground from 72 m and 96 m: what a player gets, and what the study's frames show;
- **the measured view**, 128 m by 48 m, coarse ground from 48 m and 96 m: what the budgets are judged at (D-CBCY4M2MH23FPM7A, slice/view-and-join).

## What carries the feel

### From public descriptions
- **Coarse shape and coarse surface under fine light.** The studio calls it an "almost high-resolution but low-poly art style" ([Pocket Tactics interview](https://www.pockettactics.com/valheim/interview)). A breakdown credits lighting, bloom, fog and weather, and says "composition and lighting are more important than texture quality and polygon count" ([Screen Rant](https://screenrant.com/valheim-good-graphics-lighting-low-resolution-textures/)).
- **Cheap to make on purpose.** It had to be a style one person "could easily produce by myself and that didn't take too much time" ([PCGamesN interview](https://www.pcgamesn.com/valheim/indie-game-works-chapter)). mork has the same constraint.
- **Cheap to draw.** The low polygon count "did allow us to save a lot of performance", and the resolution could be lowered "without really affecting anything visually" (Pocket Tactics).
- **What its settings offer**: vegetation, shadows, bloom, ambient occlusion, sun shafts, soft particles, depth of field ([settings guide](https://www.gamepressure.com/valheim/graphics-settings/z6e296)).

### Own judgement, from switching the parts on one at a time
1. **Ground that slopes, with a surface on it.** On stepped, flat-coloured blocks the sun and shadow alone change little: the picture still reads as blocks, only better lit.
2. **Sun against sky.** A warm sun from one side and a cool sky from above give every slope a colour of its own. It needs slopes to work on, which is why it follows from the first.
3. **Air.** Haze that takes the sky's colour along the look turns distance into layers. It is also what hides the coarse ground.
4. **Things that stand on the ground.** Grass covers the lines between blocks, and pines and rocks give the picture scale. Without them a correct hill looks empty.
5. **Bloom and tone.** They finish the picture and do not make it. They matter most at night, around a flame.
6. **Figures in the same terms**: few faces, a coarse surface, the same sun. The voxel doll breaks the picture as soon as the ground is right.

Ambient occlusion in screen space, sun shafts and depth of field were not tried: they cost full-screen reads, and the voxel light already darkens corners.

## Recommendation
Aim for the whole look, in slices, each measured before the next, with a named order of what is dropped if it does not fit. As tried it is just over the frame's budget with no crowd in view, so "the whole look" is an aim and no promise. Distant ground stays stepped. Try mork's own models on UAL's skeleton with one moving zombie, and let that zombie decide whether skelly's rigs go.

The same look without surface textures, in the same muted colours, is a coherent style of its own: cleaner, closer to a toy, and about 0.6 ms cheaper. It is further from the feel the owner named, and textures can be dropped late, so nothing is lost by aiming for them. The light alone is no third choice: it would undo the ramps and the own models the owner has already chosen (D-CY5FH4CY3BX7P2ZV). It is the first slice.

### Two things the look does to play
- **Shade hides from the eye, not from a zombie.** Someone in the shade of a hill or a tree looks half hidden, and a zombie sees them as in the open: the sim's light knows the sky, not the sun's direction. Either the shade is kept so light that it never reads as cover, or the sim learns of the sun, which is a rule of play and a cost to the server. The first slices take the light shade; the owner judges it in play.
- **Whether one can still see at night is unproven.** The prototype keeps the night curve (D-POPK6KKQKG2YHS3Z), and near ground comes out about as bright as today. That says nothing of a figure against it: in the study's own night frame the zombie all but vanishes against the wall. The study's figures and grass also take full sky light and an invented torch, not the world's light. The never-darker check cannot settle it either, since it judges the light before colour, shading, fog and post (D-YFHP4XFISQ2KNXGW), and the prototype's look skips it. So a played night, with zombies at the distances where they matter, is a gate of parts 1, 2 and 5.

The picture stays bound by D-DN5S2O3ILYK6OQWP: every part multiplies the light the check has judged and none replaces it, shade by normal keeps a floor, the tone curve leaves the dark alone, and bloom only adds.

## Parts in build order

| # | Part | Depends on | Relative effort |
|---|---|---|---|
| 1 | **Air and sun**: sun direction from the day cycle, shade by facing, sky gradient with clouds and stars, haze in the sky's colour, and the tone curve inside the draw that scales the world to the window. Timers for sky and post come with it | nothing | small |
| 2 | **Surfaces**: one array texture of low-resolution, point-sampled tiles, built from source, keyed by block | nothing; judged with 1 | medium |
| 3 | **Ramps**: slice/ramps as planned, its step 3 widened as below | in work | large, already owned |
| 4 | **Sun shadow** from a height sweep of the loaded ground | 1; ramps step 3 | medium |
| 5 | **Grass** on ground that content says grows it | 2; ramps step 6, which opens the gate | medium |
| 6 | **Glow**: bloom around flames and the sun | 1; what the others leave of the budget | small |
| 7 | **A moving zombie_1 of our own** on UAL's skeleton, drawn rigid, in every layer mork plays | 1 for its light | large |
| 8 | **The other mobs, then the player**, each once its own checks hold; skelly's readers leave last | 7 passed | large |
| 9 | **Props**: pines and rocks | 2, 7 | medium |
| 10 | **Relief** | the owner's word; before 9 if both change the generator | medium to large |

- **No part that draws starts before the last one is judged on the reference machine**, by the runs below, with what it left of the 14 ms written down once the crowd is counted. A part over its share is made cheaper, or something is dropped in the order named under Cost, before the next begins.
- 1, 2 and 7 do not wait for the ramps, so own-art need not stand still while they are built.
- 1 comes first because all others are judged in its light, and because its cost lands on every terrain pixel. The glow comes last of the light because it is the first to be dropped.
- Surfaces need nothing new in a quad, which already names its block. The table from block to tile reaches no sim, so it can live in client content; in the block's shared fields it would change the schema digests and refuse older saves.
- The frames ease over 4 cells. The shipped content's reads allow ramps of 5, so the ramps can carry what the frames show.

### What the look asks of ramps step 3
The ramps' triangles alone do not give the pictured ground. The prototype shades each corner by a slope smoothed over the columns around it, which is not the slope of its triangle, and replaces the corner shade so that eased steps no longer darken. It picks turf or earth by that same slope. All three come from a ground map of its own that no real build would keep.

So the reviewed encoding contract that opens step 3 has to settle them together: where a corner's normal comes from, what corner shade means on a slope, how a material is picked, and which tests hold the shader's copy. Otherwise the encoding is done twice, or the ground ships looking unlike the frames. The room is also smaller than slice/ramps' design counts: the ladder has since taken bits 26 and 27 of a quad's first word and bit 31 of the page header's last word, and navigation shares an agreement on what is left. Step 6 stays the gate that shows any of it in play.

## Cost and how it is paid for

### Terrain today, on the reference machine

| View | Terrain p99 | Of the 7 ms |
|---|---|---|
| measured, 128 × 48, where budgets are judged | 4.35 to 4.42 ms | about 2.6 ms free |
| shipped, 128 × 96 (B-4DRR7ZRHKC6N355G) | 6.72 ms | about 0.3 ms free |

The budget does not judge the shipped view, but the player sees it. Each part is therefore judged at the measured view and reported at both.

### What each part adds
Counts are the prototype's, read from its code. What they come to in time is in the next section; the ways to pay are estimates until built.

| Part | What the prototype adds | How it is paid for |
|---|---|---|
| Shade by facing | arithmetic per terrain pixel, and a normal across the stage | derive the normal from what is already sent: an extra varying has cost about 0.5 ms (L-Q3SNOLQFDSZW5XB5) |
| Sky | one full-screen triangle at the far plane, 2 smoothed reads for clouds | drawn after terrain, so only open sky pays |
| Haze | the sky's gradient evaluated per terrain pixel | replaces today's fog rather than adding to it |
| Surfaces | 1 to 2 texture reads and 2 to 3 smoothed noise reads per terrain pixel; 64 × 64 × 9 layers, about 0.2 MiB with mips | bake the broad variation into the tiles, leaving 1 read |
| Sun shadow | no pass, but per pixel 4 reads of an 8 MiB ground map, blended by hand, and a loop over up to 8 bodies for their blob shadows | keep only the shadow's height, in a texture whose filter blends for 1 read: 0.5 MiB for the same 256 m square, swept on a worker. The bodies' loop does not scale to a crowd and needs another answer. A shadow map would redraw the view, 1.1 ms when measured (D-ZS43UVPNS5JBWJAV) |
| Eased ground | map reads per vertex, no extra quads | the ramps' own encoding replaces it |
| Grass | 1 draw, 38,720 tufts of 9 vertices, 116,160 triangles, within 22 m | the count is content. Blades are real triangles, so nothing discards |
| Bloom and tone | 5 passes at 320 × 180 and 1 at world size; about 4.4 MiB of targets | fold the last pass into the draw that scales the world to the window; one blur round |
| Figures | 1,916 to 2,210 triangles, 850 to 900 of them the overlapping ends of rigid parts, one draw each; not in the timings | drawn as mobs are today, instanced and rigid. Fewer triangles near the camera promise nothing for a crowd: at 256 the bench draws 114,240 triangles in all, at levels derived for distance |

Grass alone is as many triangles as that whole crowd, whose actors and upload take 1.28 ms p99 (slice/crowd-draw, reference machine). It has no row in the budgets.

### The prototype timed on the reference machine
`frame`, measured view, base set, no actor in view, prototype at `31212eb6`, in ms. A prototype's figures, unoptimised: they show where the cost lies and settle no budget.

| Parts on | Terrain p50 | Terrain p99 | Whole frame p50 | Whole frame p99 |
|---|---|---|---|---|
| none | 3.65 to 3.68 | 4.35 to 4.42 | 5.31 to 5.38 | 6.59 to 6.66 |
| light: sun, shadow, haze, sky, bloom, tone | 4.93 to 4.99 | 5.70 to 5.76 | 9.98 to 10.11 | 11.65 to 11.78 |
| flat: light with ramps, grass and warm block light | 5.44 to 5.50 | 6.21 to 6.27 | 11.90 to 12.03 | 13.70 to 13.82 |
| whole: flat with texture | 6.21 to 6.27 | 7.04 to 7.10 | 12.54 to 12.67 | 14.34 to 14.46 |
| budget | | 7 | | 14 |

The terrain span holds the terrain alone. Sky, grass, bloom and tone lie outside it and show only in the whole frame, which holds everything. `flat` was timed in the content's own block colours; its frames now wear the look's muted ones.

**The whole look as tried is just over both budgets, before any crowd.** Three things come on top:
- the horde: 1.28 ms for actors and upload at 256 of today's zombies, all of them 38 m away or farther and at their coarsest level, so the look has to shed about 1.7 ms merely to meet that by day, and more for a crowd close by;
- carried lights at night: the crowd's whole frame takes 1.6 ms more by night than by day today, and nobody has timed them over the new shading;
- the shipped view, whose terrain costs 2.3 ms more today.

What the medians' differences say, as medians do not carry a slow frame's chance:

| Added | In terrain | Outside it |
|---|---|---|
| light | 1.3 ms | 3.4 ms: sky, bloom and tone together |
| ramps, grass, warm light | 0.5 ms | 1.4 ms: grass |
| texture | 0.8 ms | none |

Timed apart, by the same medians (`sun,shadow,haze,sky`, then with `tone`: the whole frame takes 7.84 and 8.77 ms, the terrain 4.96 in both), the 3.4 ms are **the sky's 1.2, the full-size tone pass's 0.9 and the bloom's 1.3**. So tone and bloom together are at twice the 1 ms that UI and post had then (2.5 since 2026-12-29, of which copying the world into a 1920x1080 window and the UI take 2.14), and the dearest of the three matters least to the feel. Folding tone into the scaling draw wins back at most 0.9 and dropping the glow 1.3; with both, the whole look and today's distant crowd would just fit by day at the measured view, if the medians' savings hold at p99.

What is behind those figures is read from the code and not measured:
- *Waste*: tone has a pass and a target of its own at world size, which the draw that scales the world to the window then reads again. The glow is blurred twice over, in a format of 8 bytes a pixel where 4 would do. Sky and haze work out both day and night for every pixel, and the sky its stars at noon.
- *Inherent*: one evaluation of the gradient where there is sky or haze, the tone curve once per pixel, and a glow of a few small passes.
- *Unexplained*: the glow's 40 reads per pixel at a sixteenth of the size are worth 2.5 whole-size reads, which does not look like 1.3 ms. The changes of target may cost more than the shading, so one blur round may win back little.

### What is made cheaper, and what is dropped
Cheaper first, since it costs the picture little: tone folded into the scaling draw; one blur round in a smaller format; day or night worked out, not both; one filtered read for the shadow; the broad variation baked into the tiles; grass thinner and nearer.

If it still does not fit, parts go in this order: **the glow, then grass beyond a few metres, then the surface textures**, which leaves the flat look. Sun, haze, tone and slopes stay, for without them the feel is gone. Flat is thus where the whole look falls back to and no way out by itself: it saves about 0.6 ms, and with a crowd it is over too until the rest is cheaper.

### Where more room could come from
1. Coarse ground nearer in the shipped view, which cuts the quad slots terrain pays for (L-GD2FKL5WRNUN7H5R). It is content, and B-4DRR7ZRHKC6N355G's review. The measured view already begins it at 48 m, so this helps the player and no budget.
2. The 2 ms of the 14 that no part owns. The prototype has spent them already; whether the look may keep any is the owner's call.
3. A world drawn below 1280 × 720. This style is said to bear it, but the size is the owner's frame.

### The measured runs that judge it
Every part is measured at the same build with its switch off and on, by day and by night, and is ruled out as built when its run passes the bound. The bounds are the budgets', not the study's. A part first gets its own timer if no span holds it: today's spans know upload, actors, terrain and the whole frame, and none for sky, grass or post.

| Part | Run on the reference machine | Ruled out when |
|---|---|---|
| Sun, sky, haze, surfaces, shadow | `frame`, `frame-walk`, and `frame-beam-night` for carried lights over them | terrain with the sky over 7 ms p99, or the whole GPU frame over 14 ms p99 |
| The shadow's sweep and the ramps' meshing | `frame-walk` and `scenario-world` | any system on the main thread over 3 ms in a frame, or its p99 over 8 ms |
| Grass, with a timer of its own | `frame` with a viewpoint in a meadow, which has to be added | terrain and grass over 7 ms p99 together, unless the owner gives grass some of the free 2 ms |
| Bloom and tone, with a timer of its own | `frame` and `frame-beam-glow` | the window's pass over 2.5 ms p99 in a 1920x1080 window |
| The new zombie_1 | `crowd-d256` and `crowd-d256-night`, the horde milestone's workload, with every zombie drawn as the new kind | the actors' and upload's p99 over 4 ms summed, main-thread p99 over 8 ms, or any system over 3 ms in a frame |
| All together | `frame`, `frame-players`, `crowd-d256` | any row above, or over 1 GiB of GPU memory |

`frame-beams` keeps its own exception and must hold its own round's limits.

## Distant ground
**It can keep plain steps.** In the shipped view coarse ground begins at 72 m, where the prototype's haze already hides about half of a hill's colour, so in a whole frame the steps read as rough hills. Enlarged, they show on a hill's outline and in the ring where slopes turn back into steps. Two ways to soften them were tried on the same views:
- **Lighting the steps as the slope they stand for**, with no vertex moved. The change is so slight that it is not worth a part of its own.
- **Easing the coarse ground too.** This does smooth the outlines, and is the better picture when enlarged. It needs corner rises in the coarse meshes and a seam rule between rings that both slope.

The recommendation is to keep the ruling of 2026-12-15, so slice/ramps is not reopened. Skelly drew slopes at every distance because "a ring where ground turns back into steps would show"; here the haze covers most of that ring.

Two things would reopen it. If coarse ground comes nearer to save time, it comes out of the haze: at 48 m that hides under a third. The frames are then taken again. And stills cannot show a hill changing shape as one walks towards it; that is judged in play once ramps are drawn.

## The ground
A draft, 2026-12-23, read three times by the reviewer and once by mork-lead-2, whose findings are worked in. Its trial is built (task/look-ground, b6c4fcc3), and on the sheet `look-ground` the owner chose it the same day: the facets are the real ground, walked up to 50 degrees, with rough-hewn cuts (D-BBQJOQ6UQIO44Q34). The owner chose facets for their shape. The study only draws them: it welds and smooths the whole view's mesh on the client, up to 0.75 m from the blocks before a further push, which no server can read. This says what the ground would be if one stood on what one sees.

### Proposed: the ground is a field, and its blocks are samples of it
- **The field.** Worldgen gets one signed number, how deep in the ground a place lies, whole and from the seed, with overhangs and caves in it: today it answers blocks by a chain of tests, so this is a new formula. It is asked at the nodes of a 2 m lattice (4 voxels) alone, and all of its parts are joined at the node, before anything is interpolated. Between nodes it is linear in each of the six tetrahedra of a lattice cell, all split the same way so that neighbours' faces match. So the ground in each tetrahedron ends in one flat plane. That is the facet, on the lattice the study draws; the study's push becomes noise at the nodes.
- **The blocks.** A generated voxel is solid where the field at its middle is above zero. On the line between the middles of a solid voxel and an open one beside it, the surface crosses within 0.25 m of the face between them. That holds on that line alone: a steep plane parts farther from the face at its edges.
- **A voxel's shape is its own word's.** Unmarked, it is what the field fills of its cube, whether its block is ground or air. Marked `off`, it is a whole cube, or nothing. No reader looks at a neighbour's voxel to know a shape, so nothing reaches across a chunk's border. The mark is stored already: digging and placing write it (D-WAOXUGTAMGD2HA2M).
- **A sliver has one owner.** A sliver is ground in an unmarked voxel whose middle is open. Its owner is the first of the voxels below, at -x, +x, -z, +z and above it whose middle the field fills. The field alone says so, never what was dug since, so it is the same for everybody, for ever. A sliver with none of the six is its own.
- **Digging** marks the voxel dug and every unmarked sliver it owns: at most seven voxels. A sliver that touches the dug voxel but belongs to another stays. Aiming at a sliver digs its owner, or the sliver itself where the owner is gone or it has none, so all ground that is seen can be dug.
- **What is left hanging stays**, as blocks do today: nothing in mork falls. A fin of ground whose foot is dug away is one more such piece. The owner wants that fixed, in a slice of its own (U-NKRKKR4ZQKDC7326).
- **Placing** puts the block on the side of the ground voxel that its plane faces most, and makes whole cubes of two voxels of natural ground: the one aimed at and the one under the new block. Aimed at a sliver, the block takes the sliver's own voxel, in its place, and the owner becomes the whole cube. Only voxels whose middle the field fills are made whole, so none has to be given a material, and a block with no solid voxel beside it is refused, as today. So nothing shows daylight where it was set down, be it on a floor or against a wall. Its other sides may stand up to a voxel's part from the ground beside them. The edit is refused where any of the cubes would hold a body, and that includes the placer's own feet on a slope, which may prove a nuisance.
- **No node of the field is sent.** Both sides generate from the seed (D-276Z5EFVMZJ73CIW), so both have the nodes: 125 for a chunk of 16³ voxels. An edit that writes several voxels, though, is new to the wire and to prediction, which follow one address and one chunk's version for each build. See what is not worked out.
- **Worldgen's buildings** are cubes, so their blocks and the air inside them come marked.

### One surface under every reader
The height under a point, the highest under a footprint and where a ray meets the ground follow from four nodes and the word of the voxel. The places where they meet are fractions, so one stated rounding is part of the contract, as the ramps' fixed corners were. That is enough for wheels and shots, not for a body: a facet may be upright, or a roof. A body's box has to meet the planes themselves, in sweeps, with a rule for steep ones. **This is the largest unknown**, larger than the ramps' step 4, and it must be shown to work before anything of the ramps is removed.

### What becomes of slice/ramps
| Step | Becomes |
|---|---|
| 1. The model | its questions and `Unknown` stay; how a slope is derived from the blocks around it goes, and the longest run with it (D-QZISIUP3SJF32466) |
| 2. Stored modes | stays. `on` with a length means nothing on natural ground |
| 3. Drawing | the encoding goes (D-BS55ZLRSLFWP4UP5) for one of facets in the same paged draw; what it owes the seams, the culling and the capacities stays owed |
| 4. Walking and standing | the same readers, and more work: a body against planes of every angle. The horde's reduced steps read ground nobody holds, through worldgen's `PointReader`, so that has to answer nodes and marks too, within its bound of reads. `overlaps_solid` and `rests_on` move in the same step as walking, or every mob on a slope is stuck in a block |
| 5. Rays and sight | the same work, over planes |
| 6. The gate | stays, and opens with the new generator |
| 7. The ramp tool | the owner's: a slope a player makes would need the ramps' model kept beside this one, for placed blocks |

Two of the slice's criteria would be false and are the owner's to change: which rises ease (1), and that content says which blocks ease and how far, with no code for a new one (5). Under a field, the generator decides the shape and a block only what the ground is made of. Every generator, a mod's too, must then answer a depth.

A new generator starts worlds anew, which D-EMEOATUI2UBTABFN asks for in any case, with trees and rocks; done together, it happens once.

### How steep, and what stops a body
One block of rise is walked today and two are a wall (D-4DJW22T654YXHX4K). That stays for what is cut and placed, whose sides are upright however low they are. Facets have every angle between, so natural ground needs a number beside it: how steep it may be walked. It decides what shelters a player from a horde that walks straight (D-4CAVBY52XNUR55NB), so it is a question of play, and the owner's. The relief decides how often it matters:

| Relief, by its heights alone, with the push; samples of six places, so a guide | Median steepness | Over 45° | Over 55° | Bend within 1 m, median and p90 |
|---|---|---|---|---|
| as shipped | 56° | 70 % | 52 % | 12°, 46° |
| the study's calm one | 43° | 46 % | 21 % | 14°, 45° |
| the same, its 4 m bumps a third | 34° | 23 % | 5 % | 9°, 26° |
| hills halved as well | 27° | 13 % | 2 % | 10°, 27° |
| calmer still, no mountains | 15° | 0 | 0 | 8°, 21° |

So the facets do not make a world one can walk; a calm generator does. The study's pictures looked calm as its smoothing took the bumps away.

**Vehicles**, the ramps' first purpose: a ramp climbs half a metre over up to 2.5 m, about 11°, and is flat between. A facet is about as long as a car, with bends between that a wheel feels, sharp ones where the relief is rough. On calm ground that is ordinary rough country, on the shipped relief no car would do. It is reasoned; the owner asked for a car to be tried on it, which is under way with Rapier.

### Distant ground
The same field on lattices of 4 m and 8 m draws far hills in larger facets. The owner chose it on 2026-12-23 (sheet `rough-ground`), in place of the steps they had picked when near ground was steps too. Far ground still has to show large diggings and buildings, which the field does not know, and the seams between lattices need closing. Neither is worked out.

### Measured before the trial
On gpc21, in `/scratch/agent2/mork/look-study/ground` (`field.py`, `slivers.py`, `steep.py`), with the generator's noise copied:
- The mesher never merges faces, so the counts compare for ground nobody touched: 166 polygons for each chunk column on the calm relief and 191 on the shipped one, where blocks show 565 and 660 faces; with caves 502 and 1,186. Cuts, borders between materials and the page's words for each are not in it.
- Ground in voxels sampled open comes to 11 to 19 voxels' worth a chunk. On calm ground without caves 99 % of it rests on the voxel below; with overhangs or caves a quarter to a third rests on one beside. On a diagonal one alone: 0.4 % at most. Ground with no solid voxel around it at all: at most one piece in a hundred chunks. It exists, so the rule above covers it.
- Caves: with them a tenth less of the volume is open. All that is open, the sky's air with it, falls into 550 pieces where the blocks give 213, counted in a cube of 64 m whose edge cuts pieces too. The largest is 0.77 of it, 0.66 with the blocks. So thin tunnels break up, and how many caves are closed by it is not known. A 1 m lattice takes four to five times the polygons and leaves 519 pieces.
- The scripts copy the generator's noise but round otherwise than its integers do, so none of this is today's world to the voxel.

### Other ways
| | For | Against |
|---|---|---|
| **Facets as a skin over ramps** | ramps' steps 4 and 5 go on as planned | one walks, shoots and drives on ground that is not the one seen, by up to a metre; feet are lifted for the picture, shots are not |
| **Ramps, coloured in facets** | one surface, nearly built, eased by content | the ground's form is half-metre steps eased over 2.5 m, not the shapes the owner chose |
| **Digging bends the field** | round, natural craters | a dig moves ground up to 2 m around, under others too; half-metre building does not meet it; the marks and the wire change |

### What the trial showed
Built on task/look-ground at b6c4fcc3 (`core/src/look_ground/`, throwaway) and drawn by the real client in software: the field, the marks by the rules above, square and rough-hewn cuts, the same hill with ramps, and the hill coloured by what may be walked. A cave and an overhang are bored by hand. The pictures are on the sheet's shelf folder.
- **The rules hold together.** The generator and the drawn shape agree on all 9,601,024 voxels of the stage. Its mesh has no open edge and no doubled face, square or rough. 1,216 marks were made and no act refused.
- **Noise at the nodes is 0.9 voxel**, twice the study's upward push, since a node no longer moves sideways; at 0.45 the hills look flatter than the study's. The median bend is then 14°, as in the study, and 14 % of the ground is over 50°.
- **Polygons a chunk column**: 129 on average over 1,021 untouched ones (169 triangles), 406 at most. The tunnel's column takes 375, the built floor's 413. Buildings the generator makes reach 21,195, as their faces are not merged. Nothing was timed.
- **A lone block's height varies**, from 0.25 to 0.75 m over level natural ground: 0.72 and 0.28 m in the two worst cases drawn. Every walking kind steps 0.6 m, so the same block is a step in one place and has to be jumped in another, and the gorehorn's jump, 0.33 m, does not clear the high one. So "one block is walked" (D-4DJW22T654YXHX4K) does not hold from natural ground up to a placed block.
- **The rule for slivers at a hole's rim is unclear in use.** One that touches the hole but is owned from outside stays, which looks like the rim. Aiming at it digs its owner, outside the hole.
- **The fixed lattice shows** as long straight creases from some places, which the noise does not fully hide.
- **Ramps, drawn the same way,** look well close by, in smaller patches. Far off steep hills look like scales, and rises of two blocks stay as dark squares.
- **Going down has no limit** in the trial's walk, and jumping up ground too steep to walk was not looked at. Both need a rule.

The walk follows the height under one point, so it proves nothing of a body's box. That is the first task now that the owner has said yes, and a mob that walks the hill in both tiers belongs to it.

### Not worked out
- A body's box against planes, above all in low tunnels, at cliff edges and under roofs of rock.
- Light is of voxels, so a facet takes its light from the open voxels beside it, and may show their edges by torchlight in a cave.
- An edited chunk is stored whole, so that no generator is needed to read it (D-XKHGXTMKAA3T5NQO); its unmarked voxels would need the field again. A save already refuses another generator, but a hash of the voxels no longer tells two fields apart.
- A chunk whose voxels are all sampled open may hold slivers, so what skips empty chunks has to ask the field.
- Navigation's graph is of voxels. The horde does not use it now, but a later kind may.
- An edit of several voxels, above all across a chunk's border: that all of it lands or none, its acknowledgement, its rollback, and one chunk's news arriving before the other's.
- What a chunk's rebuild costs after a dig.

## Models

### The routes

| Route | What it takes | Relative effort |
|---|---|---|
| **A. Built from source by code**: low-poly parts written as shapes on named bones, baked to glTF at build | a small library of shapes, a build step; no art tool. Faces and hands stay simple, and kinds may come to look alike | small per model once the library stands |
| **B. Made by hand** in a modelling tool, imported as glTF | a person who models, and sources in a tool's own format | large per model |
| **C. Generated**: a volume turned into a mesh at build, then reduced | a mesher, a reducer, rules for joints and colour. Tends to look melted | large before the first model |

**Recommended: A, with glTF as the door.** The core reads only the baked glTF, so B stays open to mods and to us for any model where code is too plain. The study's figures, pines and rocks were all made by A. They show a target style; they compare neither ways of authoring nor rigs, since a code-built figure on skelly's bones could look the same.

What would change this: the owner finds the figures too plain near the camera; or the third or fourth zombie kind cannot be told from the first by its outline. Then B for those models.

### Drawn rigid
Each part hangs on one bone, as today. The horde milestone asks for instanced rigid bones, and the derived levels depend on it: a face with corners on two bones sends its whole kind back to full detail (D-R37EWRSJYI4E3JIJ). Parts overlap at the joints, so an elbow shows as two pieces meeting rather than a bend; sleeves, cuffs and boots can hide most of that. The study's figures are drawn this way, and in stills the joints hardly show; a thigh can come through a coat's skirt. Skin that bends would be a proposal of its own later, with its own levels and its own crowd runs. It is no part of this choice.

### UAL's rig
The owner's lead, for the many clips that come with it. **It is a good candidate and not yet a proven one.** What the study proves is narrow: figures of mork's own stand on its skeleton in single moments of three clips, posed by the study's own script. Nothing moved. No clip has been through mork's composer, and no layer has run over one.

What speaks for it:
- In all 43 clips of the free file only the pelvis is ever moved; every other joint only turns. That is the form of a pose in the core: one root, and a rotation per bone.
- The player and the three mobs all go on two legs, so one skeleton could serve them. A gorehorn needs longer bones and more bulk. Playing a clip on other proportions is untested.
- It is CC0: skeleton and clips may be shipped and changed.

What has to be converted, and may fail:

| What the composer needs | What UAL has | What it takes |
|---|---|---|
| The counter-turn bone is a direct child of the root, and one bone gives the whole turn back | `root → pelvis → spine_01`, and a spine in three | drop UAL's outer root, which never moves, so the pelvis is the root and `spine_01` its child. That one low joint then takes up to 60 degrees alone; if it looks wrung, the composer has to learn to share the turn |
| Joint limits, for the counter-turn, the look and the aim | none | written by us, bone by bone |
| Extents per bone, for a mob's ground fit | none | measured from our own parts at the bake |
| A strike that keeps the actor's facing over turned hips, and a shoulder that follows the look | whole-body clips | the strike's compensation and aim are the composer's own and stay; each clip's layer bone, shoulder and limit have to be found |
| A mob's attack and flinch as differences laid on any pose | whole poses | taken as differences at the bake, or the mob path learns the doll's way |
| At most 64 bones, turned in rest-world axes | 65 joints, 40 of them fingers and their tips; rest frames turned differently from side to side | fingers dropped and frames converted at the bake |
| Each gait's pace and stride | not stated | measured from each clip |

### One moving zombie before anything is retired
Part 7 is a zombie_1 of mork's own on UAL's rig, drawn rigid, through the core's composer: walking and turning its body to its travel, feet on the ground, head on its target, striking and flinching while it walks. It proves itself when:
- the owner has seen it move in play and finds it no worse than the shambler;
- the core's poses match a second, separate reading of the same file, and tests of selection and playback hold for it as they do for today's figures;
- it holds the crowd runs above.

Until then skelly's models, rigs, clips, fixtures and checks all stay, and D-L5Z3CAXLHO5IQNRE stands. If it fails, the same parts go on skelly's bones, and only the bake is lost.

Afterwards each kind moves by the same proof. The fixtures are the real loss when the last one has moved: today the port must match skelly's own code to 1e-11. A second reading of the file is a weaker witness, and says nothing of the layers; stored poses only show that something changed. The two motion paths, the mob's and the doll's, live on side by side the whole time.

### What the player needs besides, before it moves over
- **Dressing.** The doll and its assembler were chosen so that worn pieces seat on the same bones by the same data (D-L5Z3CAXLHO5IQNRE). The study's survivor is one mesh with coat, pack and torch baked in, which would be a dead end. So the player is a bare body in parts, and every garment a model of its own on the same bones that says which parts it covers. The assembler stays, reading glTF parts instead of skelly's.
- **Grips.** What a hand holds hangs on a named point of the hand's bone, stated in the model. The study's torch was simply built into the hand.
- **First-person eyes.** The eye is a named point on the head's bone, held to the kind's eye height at load as now, and the neck and head are still hidden by collapsing their bones, which rigid parts allow. The strike has to be swept again for an arm crossing the eye.

### Motions with no clip

| Motion | In the library | How the gap is filled |
|---|---|---|
| Idle, walk, jog, sprint, jump in three parts, crouch, swim, death, hit to chest or head, punches, sword, pistol, torch idle | yes, in the free file | |
| Breaking and placing | none by that name; `Interact`, `PickUp_Table`, punches and a sword swing are near, and the second library lists harvesting and planting | a jab plays both today and can go on doing so; a dig swing is the first clip worth authoring |
| Strafing and backing | not in the free file; 8 directions are listed for the paid one | the legs turned to the travel, as now |
| Zombie shamble and attack | not in the first library; the second lists a zombie walk and a scratch in its free part | those two, once their files are in hand. Part 7 can start on the plain walk and a punch |
| Climbing a ladder | none found; the second has a one-metre climb up | author it: a short cycle. mork plays no climb clip today either |
| Turning to look | none needed | the look layer |

Own clips are written as source, a few keyed poses on the named bones. Nothing was bought and nothing needs to be. The names of the second library's and the paid clips are from public pages, not from files.

### Licence, and how a mod adds a model
Models from source here are mork's own. UAL's files belong in the pinned asset packs, not in git history, and naming Quaternius is decent though not owed.

A mod ships glTF parts on the shared skeleton, named by a kind's content with that kind's clips by role: the same path as the game's own (D-3POLEMZNRYHNLS6C). Bones are matched by name at load, and a missing one is an error that names the file. Light, haze and coarser levels come without asking. A model on a skeleton of its own brings its clips and its map of bones.

## Relief
The study's frames use gentler hills than the shipped world. Trees and rocks are a matter apart: they suit any relief, and one frame now shows the shipped relief with the same dressing, so the two worlds can be compared by their ground alone.

| | For | Against |
|---|---|---|
| **Mixed**: gentle ground where one lives and travels, steep regions kept to be found | the look works where most play happens, and climbing, lookouts and hard ground stay | most to design: where the steep regions lie and how one passes into the other. The look is weaker there |
| **Calm everywhere** | the look works everywhere | loses the vertical play that cliffs and floating pieces give |
| **As shipped** | no work, no worlds lost | much of the ground climbs by two blocks and more, which ramps leave as walls, so the look is weak in many places |

**Recommended: mixed.** The first draft had calm everywhere, for the picture's sake; but the cliffs are play, and both ways cost the same broken saves. Either one starts worlds anew (D-D6P6OYIFXHKOTV7Z), and so do trees and rocks if the generator places them, so they go in one change. Caves stay in all three: the study's switch lowers the hills and takes away overhangs and floating pieces, and leaves the caves.

## What is faked in the frames
- **The slopes are drawn, not stood on.** The sim still has steps; the figures and grass are set on the drawn ground. Only the top surface of each column eases, over 4 cells, and not by slice/ramps' rules.
- **The world is calmer than the shipped one**, by a switch in the generator. The `wild` frames show the shipped relief.
- **Pines, rocks and figures are placed by hand.** Nothing collides with them, and the pines' shade on the ground is stamped in.
- **The figures are still**: one moment of a clip each, with no layers and no coarser levels, on the sky's light and one torch. Their own shadow is a round blob.
- **The torch** is mork's carried light with a warmer colour and a flame drawn over it.
- **The sun** stands in one place by day and is the moon by night; it does not follow the clock.
- **Grass** takes full sky light everywhere, so it would glow in a cave.
- All frames are the real client's render path, in software. They judge looks and never speed.

## What does not carry the feel yet
- **Rises of two blocks and more stay walls**, by the ramps' rule, and show as bare plates of earth in the turf. Rock on them, or a relief with fewer of them, would help more than any light.
- **The shipped relief** works against the look. The caves under its cliffs turn into black patches in a bright haze, and the prototype's easing leaves dark specks along their edges.
- **Hills beyond the haze cut the clouds.** A fully hazed hill takes the sky's gradient without its clouds, so its outline shows as a hole in a cloud. The first slice has to blend the two properly. A faint line at the horizon has the same cause: the gradient changes too fast there.
- **Windows** are flat blue panes, and buildings are boxes.
- **Earth turns purple-brown by torchlight**, a fault of the colours, not of the method.

## Risks and open questions
- Whether the look, made cheaper, leaves room for the horde at night with lights carried, and what it does to the shipped view.
- Why the bloom costs what it does, and whether folding tone away wins its pass back.
- Whether a lighter shade still models the ground, or the sim has to learn of the sun.
- Whether zombies can be seen at night in grass, against textured walls.
- Sun shadow from a height sweep cannot shade under an overhang or inside; sky light does that. An overhang's edge will look wrong at noon.
- The sun moving makes every shadow crawl, and re-sweeps the map. It may have to move in steps.
- Everything in the conversion table above, until the moving zombie answers it.
- How a figure's face holds up close: the study shows none nearer than about 4 m.
