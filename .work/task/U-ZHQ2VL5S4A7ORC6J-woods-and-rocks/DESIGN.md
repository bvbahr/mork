# Design: trees and rocks on the map (task/woods-and-rocks)

The new map is laid out from a seed as five kinds of country with places and roads, and it is bare. This design settles two things, by pictures: what grows and lies there, and the rule that places it. "Plant" below means a tree or a loose rock. Nothing of it is built.

**What it does not settle.** How plants stand in the way of players, zombies, cars and shots gets a design of its own, just before it is built. Section 3 says only what is meant, and lists what that design has to answer.

**How sure a figure is.** *Measured*: by whom is said. *Worked out*: from the rule or a reckoning. *Guessed*: my judgement. *Run*: a throwaway program of this task, with the rule as written here, on the map as `task/map-walk` builds it. It took seeds 1618033988749 and 5 to 11, two regions of 3 × 3 km each, 151 km² in all.

## 1. What stands where
Trees per hectare (100 × 100 m) are the mean inside a wood; a step is 0.75 m. "One look" goes from a random spot in a random direction to the first trunk or boulder, on level ground, and half of the looks end sooner. One sees 184 m at most. All from the run.

| Country | Under wood | Trees/ha in it | One tree every | One look inside | Outside | Rocks/ha, small and large |
|---|---|---|---|---|---|---|
| Farmland | 13 % | 290 | 5.9 m, 8 steps | 86 m | 184 m | hardly any |
| Wooded hills | 49 % | 335 | 5.5 m, 7 steps | 43 m | 154 m | 4 and 1 |
| Gullies | 19 % | 150 | 8 m, 11 steps | 143 m | 184 m | 15 and 3 |
| Crags | 29 % | 180 | 7.5 m, 10 steps | 88 m | 183 m | 30 and 6 |
| Mountains | 37 % | 135 | 8.6 m, 11 steps | 101 m | 166 m | 45 and 9 |

"Under wood" is where the rule wants a wood; steep and high ground thins it. These are tendencies of the rule, for the pictures to judge:
- **Farmland: copses.** Small woods of pine and a leaf tree, half of them under 40 m across, with some 200 m of open field between them. Marks to steer by, and hardly anything else.
- **Wooded hills: woods with clearings.** Pines, some tall. Half of the woods are under 76 m across, one in ten over 270 m, and the open ground between is about as wide.
- **Gullies: dead trees.** Thin and mostly bare trunks. The shape of the ground is the cover here.
- **Crags: pines among rocks.** Small woods, and rocks on the slopes. They may differ from the mountains only by degree, which the pictures have to show.
- **Mountains: trees below, rocks everywhere.** Trees thin out between 85 and 115 m of height. Below that there are 75 a hectare over all, above it 11; rocks rise from 47 to 66 (*run*).

**How well a wood hides.** One look that ends is not a person hidden: whoever sees any part of a body sees it. From an eye at 1.6 m in a wood, a person standing on level ground is hidden wholly this often (*run*):

| | At 15 m | At 25 m | At 40 m |
|---|---|---|---|
| Wooded hills | 13 % | 21 % | 31 % |
| The other four | 8 to 12 % | 11 to 17 % | 17 to 24 % |

**Whom a wood helps.** The horde more than the player, if it is as the reckoning of section 3 has it: there a horde loses about a second in 100 m of wood. That was a simplified walk and not the game's, so it is a guess about play until the obstacles are tried. A player in a wood sees a horde later, and their steps carry as far as in the open, as hearing goes by distance alone (`server/src/hearing.rs:23`). What the player gains is that a zombie loses sight of them now and then, and cover from another player's shots.

**What changes it**

| Thing | What it does |
|---|---|
| Slope | Trees stand in full to 25°, thin out and end at 40°. Rocks are few on level ground, grow more from 12° to 30° and end at 50°. Steeper ground is bare rock, shown by the ground's own colour. |
| Height | Trees thin out between two heights that the country names. Only the mountains have them within reach. |
| Road | 4 m stay free between the tread and a body. Banks and cuts carry plants as their slope allows. With that, one sees some 80 m along the sharpest bend (*worked out*). |
| Tunnel | Within 12 m of its mouths it counts as road. Farther in, the ground over it is ground like any other. |
| Place, lone building | 4 m stay free between a body and a place's level ground, or a lone building's walls. |

Bushes are left out: without a body they are small growth, which milestone/own-art has.

## 2. The rule
The world is divided into cells of 4 × 4 m, four to a chunk's column. A cell has at most one plant.

1. **Spot.** The seed and the cell's numbers draw a spot in the cell, in 256ths of a voxel. The cell holds its low edges and not its high ones, so a spot belongs to one cell. One cell in eight is drawn large.
2. **Rank.** Large before small, then the greater drawn number, then the greater x of the cell, then the greater z. So no two cells are equal.
3. **Room.** The cell stays empty if a cell of higher rank among its eight neighbours has its spot nearer than 2 m, or nearer than 4 m where either is large. It asks only what they drew, not whether something stands there, so no question runs on. The price is a few needless gaps.
4. **Wood.** A slow noise, two parts in cells of 128 m and one part in cells of 32 m, is held against the country's threshold. From open to full takes some 6 m (*run*), so a wood has an edge. The countries' numbers blend as their heights do.
5. **Chance.** Out of 65,536. The tree's chance T comes from wood and country, and is multiplied by what slope and height leave of it. The rock's chance R comes from country and slope, and is multiplied by the rest, 65,536 − T. One number is drawn: under T it is a tree, under T + R a rock, else nothing. The two exclude each other and never pass the whole.
6. **Kind.** Each country has weights for four lists: small and large trees, small and large rocks. The cell's size picks the list, so a large plant never stands in a small one's room. The lists are those of the nearest country and do not blend; the share of dead trees is a number and does. An empty list leaves the cell empty.
7. **What yields.** Road, place and lone building, as in the table, measured from the plant's middle: 4 m and its body's radius, taken as 0.5 m for small and 1.5 m for large.

**What it promises:** the distance between two plants' middles, and so at least 1 m between two bodies. It promises no free way: beside a cliff, a bank or what a player built, a plant can close a gap.

**Whole numbers, to the bit.** Every step from full to nothing is a straight line between two whole numbers, multiplied first and divided last, rounded down. Which bits are drawn, the noise's scale, the order of the divisions and the trial's lists stand in the program the run used: on the shelf, `woods-and-rocks/rule.rs.txt`. Trial and generator give its plants, and once the pictures are accepted a pinned hash of them takes that file's place.

**Height and slope of a spot** are those of the one facet it lies on, the same the ground is drawn from. A lattice cell is cut from its lowest corner to its highest, as in `core/src/world/map/lone.rs:187–196`; a spot on the cut belongs to the half with the corner along x (`f >= g`). With a, b, c the heights of the facet's three nodes in the order that code reads them, the slope is the root of (b − a)² + (c − b)², in 1024ths; 25° is 477, 40° is 859. The heights are the ground's as roads and places have left it (`Foot::ground`), so in a cut they are the cut's. Over a tunnel it is the hill's surface, not the room below; its cover is at least 4 m thick, and the mouths are kept clear. All nodes lie in the cell's own square or on its border.

**One square's list is enough,** and has to be, since a cell reads only its own.

| In the list | Today, on `origin/task/map-squares` at f83d0b899 | To change |
|---|---|---|
| Roads | Every link whose corridor touches the square (`asked.rs:434`, `links.rs:145`), which holds all that lies within 63.5 m of its road (`mod.rs:66`). A plant asks for 9 m at most. | nothing |
| Places | The square's own and its eight neighbours' (`list.rs:186`). Their level ground stays in their own squares (`content/worldgen/map/validate.rs:14`). | nothing |
| Lone buildings | Only its own (`lone.rs:85`), whose walls may come within 2 m of the square's edge (`lone.rs:27`, `PLOT_MARGIN` 4). So a plant beyond the edge can stand too near a wall it does not know. | walls keep 5.5 m off: 4 m and the largest radius |

**The change:** `PLOT_MARGIN` becomes 11 voxels, with an assertion that it is not less than the clearance (8) and the largest radius (3) together. The comment at `lone.rs:15–16` then says 10 places for a 48 m side in place of 24. In `tests/lone.rs:139` the bounds 4 and 124 become 11 and 117. The digests at `tests.rs:382` change, as the buildings move. The spots chosen in `tests/lone.rs:126` and the counts of lone buildings in DESIGN-map.md have to be looked at again. In the run, 2,672 buildings stood in place of 2,687. The fault is rare: among those 2,687 the run met no plant too near a wall. The change makes it impossible.
**The test for it:** a cell asked alone, and with its chunk, gives the same at square and region corners; and no plant of any square stands within 4 m of any square's building.

**What content names.** For each plant its model, its size, its body's radius and height. For each country the wood's threshold, the chances of a tree inside and outside, of a rock on level and steep ground, the two heights, and the four lists. The core knows only plants with weights, slopes and heights, so a second game can grow mushrooms by the same words. **Checked at load:** at most 16 plants; radius at most 0.5 m if small and 1.5 m if large; each chance within the whole; the lower height under the upper; a list for each chance above nothing.

**The run's numbers, to start from** (*guessed*, then judged by section 1). In the order farmland, hills, gullies, crags, mountains. Threshold of 255: 178, 112, 164, 152, 146, full 8 above it. Of 256: tree inside 200, 235, 90, 150, 170 and outside 1, 6, 8, 10, 6; rock on level ground 0, 1, 3, 5, 6 and added on steep 4, 12, 20, 40, 55; of the trees dead 20, 25, 200, 60, 50. Heights in voxels, where trees begin to thin out and where none is left: mountains 170 and 230, the others 2,000 and 2,060, which no ground reaches. The leaf tree was counted as a pine.

These numbers are part of a world, like its relief: changed later, they move trees in worlds that exist. They are settled by the pictures and frozen only with the generator, after section 6.

## 3. What a plant is in the world
**What is meant.** A plant is a model with a simple round body, worked out from the seed and not stored. A rock's body has a flat top. It stops players, zombies near and far, cars, shots and thrown things, and a zombie's sight and carried beams. It does not stop daylight: the sim does not darken under trees, so the picture may not either, or players think themselves hidden (D-DN5S2O3ILYK6OQWP). So trees throw no shade on the ground.

**Why not otherwise.** Trunks of blocks are half a metre thick and square, and hold up a horde, as the table shows. The ground's own depth has a point every 2 m: no trunk can be made of it, and a 1 m rock becomes a bump 4 m wide that one walks over. Outcrops of 3 m and more belong to the ground, and are left out here as they change the relief.

**Boughs stop nothing, so they must not seem to.** With the study's pines half of the looks in a hill wood end within 7 m (*run*), while a zombie would look straight through. So nothing of a model lies between 0.6 and 2.2 m above the ground outside its body, but for a hand's breadth. The middle pine gets a longer bare trunk, the low one becomes narrow. The figures of section 1 assume this. On slopes boughs still come down to the eye.

**Why round.** *Run*: 200 hunters in a block, 3 m/s, through 100 m of hill wood at 12 thick spots, on level ground, with a simple rule for keeping apart. This is not the game's own step, so it speaks for the shape and says nothing sure of how a horde fares.

| Trunks | Half are through after | Stood 0.5 s or more, of 200 | Not through after 120 s |
|---|---|---|---|
| none | 35 s | 0 | 0 |
| round, the walker taken as a circle too | 36 s | 0 to 6, the longest 1.4 s | 0 |
| square, like blocks | 36 to 38 s | 73 to 136 | 1 to 25 |

**Breaking and removal.** Zombies break a plant that bars their way, slowly, as they do blocks, and players break any they choose, both from the start (section 7). Else a boulder could keep a player safe for ever. A plant is also gone when the ground it stands on is dug away, by whomever: a tree may not hang in the air. From the first day a world keeps a record of which plants are gone, and everyone asks it. What felling takes and gives can then come later without starting worlds anew.

### To be answered by the design of the obstacles
It is shown to the horde's lead before anything is built. H and M are the numbers of the review (shelf, `woods-and-rocks/design-review.md`), and that design answers its points as they stand there. What follows is each in short.
- **H1** What plants cost a far mob, all reads counted: 128 are allowed for one turn, 500 for all in a tick, and a way is up to 15 pieces (`server/src/sim/reduced.rs:49–57`, `reduced/walk.rs:1–9`).
- **H3** Which columns a mover, ray or fall has to ask, as a body reaches out of its own column and up through several chunks, within the 16 m that a far mob may read; the same when a far mob becomes a near one; and that what is not loaded counts as unknown, not as empty.
- **H4** How a mover pushed off a plant stays out of walls, steep facets and low ceilings (`core/src/movement.rs:712`), also with its pack pushing, in a jump, and on a rock met from uphill; that it still stands on something afterwards; that the client's replay does the same; and which place it keeps when it is wedged.
- **H5** What a zombie does that a plant holds fast, or whose player stands on a boulder. Its test for being stuck stays (tiers' `DESIGN-straight.md`, section 5). A round trunk makes standing rare; it does not rule it out.
- **H6** That near and far zombies go round the same side and end within 0.15 m of each other (`DESIGN-straight.md:58`), also when one changes over halfway round.
- **H7** How a removal reaches all: which voxel holds the plant up, in the same tick as the dig, also when a zombie breaks that voxel or the ground under it is left hanging; saved, sent again if lost, known to one who joins or comes back later, undone with a refused dig, and seen by ways, sight and light; and that who stood on it falls.
- **H8** That there is always room for a dig that is allowed, however many trees were felled before: a world may be set to 65,536 edited chunks (`core/src/content/server.rs:57`, `:781`). One day cannot stand for four plants of a column.
- **H9** One rule for what a trunk closes to sight and beams. No set of voxels does it both without gaps and no wider than a thin trunk wherever it stands, so either the picture and the sim may differ by a bound that is said, or the body itself is met exactly. It holds for sight (`core/src/world/perception.rs:351`), for both levels of a beam (`core/src/world/cone.rs:203–218`) and for the light the picture never falls under, and is made anew when a plant goes. Shots and the building aim meet the exact body (`core/src/build.rs:293`).
- **Breaking** (from the owner's answer, not the review) What a plant withstands and from whom; how a zombie comes to strike one and how a player does without a tool; where its damage is kept, how it is shown and what is sent of it, beside the damage of blocks and the cracks that show it.
- **M6** How to try it as a whole, small, before the generator's numbers are frozen, and that plants stop nobody until movement near and far, removal, sight and drawing agree.

## 4. How it is drawn

| Distance | A tree is | Triangles |
|---|---|---|
| to 24 m | the full model | about 350 (the study's have 300 to 412, *measured* here from its source) |
| to 60 m | half the boughs | 100 (*guessed*) |
| to the view's end | a crown in two tiers on a trunk | 24 (*guessed*) |

Rocks have 56 to 104 triangles in full (*measured* likewise), then 30 and 12 (*guessed*). The coarse forms are derived at load, as the mobs' are.
- **Change of form.** Each keeps the full one's height and width, and its trunk's or rock's outline. Up and down switch at slightly different distances, so nothing flickers on the line.
- **The view's edge.** Plants come and go with their column. Haze begins at three quarters of the view and is full at its end, so a tree arrives in the sky's colour. An 8 m tree is still 27 of 720 lines high there (*worked out*), so if the haze is not full, one sees it turn up.
- **Coarse ground** may lie off a far foot by more than near ground does. So trunks and rocks go on below the ground.
- **Draws.** One for each kind and form: 27 with the trial's nine kinds, 48 with all that content may name. Putting plants together by chunk would save draws, not triangles, and make removal harder. It is looked at again only if the draws prove dear.

**The thickest view of each country,** counted by the run in a picture 102° wide, all plants taken as trees, hills hiding nothing:

| Country | Plants to 24 / 60 / 128 / 184 m | Triangles to 128 m | to 184 m |
|---|---|---|---|
| Farmland | 28 / 130 / 546 / 1,081 | 30,000 | 43,000 |
| Wooded hills | 30 / 149 / 608 / 1,234 | 33,000 | 48,000 |
| Gullies | 20 / 89 / 360 / 679 | 20,000 | 28,000 |
| Crags | 23 / 109 / 482 / 961 | 26,000 | 37,000 |
| Mountains | 24 / 114 / 473 / 949 | 26,000 | 37,000 |

**What it costs is a guess until measured.** By the triangles of a crowd (114,240 in 1.28 ms, *measured*, slice/crowd-draw) the hills take 0.5 ms; by those of the look study's houses and people (45,000 in up to 2.4 ms, *measured*) 2.6 ms. Neither says what crowns over one another, beams, uploads or picking the forms cost. For the generator I guess 1 µs a column, beside some 70 µs for a surface chunk.

**What gives way, in order:** the full model ends at 16 m and the second form at 40 m; then crowns get simpler, down to a cone. Trunks and rocks that hide or stop someone keep their outline until the haze has them. No tree is left out in the distance: it would show someone behind a trunk that still stops the shot. If that is not enough, fewer trees are the owner's word, since it changes play.

## 5. The trial for pictures
On the map walk's client, on a branch that is never merged. Nobody collides with anything.
- **Kinds:** the study's three pines with the trunks of section 3, its dead tree and three rocks. New: a round-crowned leaf tree and a boulder of 2.5 m. The full model and the far form are enough.
- **Placing:** the rule itself, in the core, with the change to `PLOT_MARGIN`. Plants are handed to the client column by column as it moves, not as one fixed file, and drawn with one call for each kind.
- **Spots**, in voxels: hills by the road (-1299, 2805) and in the wood (-1249, 3155); copse (1498, -1071); bare start (-577, -144); cut (-2532, -2785); tunnel (-477, 4204); the shack at (864, 4071), 7.5 m from its square's edge, with trees on both sides of it. Up and down a wooded slope of 18° at (3840, -9088), which rises toward higher z.
- **Countries at like relief**, 11 to 13°: hills (-2816, 2944), gullies (-1792, -10112), crags (-3584, -8704), mountains (-5888, -5888). Farmland has nothing that steep.
- **Pictures:** each spot on foot, and from the road where there is one, by warm day and by night with a light; by cold day only the hills. A person at 15 m and at 40 m on the slope, seen uphill and downhill through the boughs, with the body's outline shown and hidden. A full turn in the hill wood. A film of a walk toward a wood from 184 m, and one along a road at 15 m/s.
- **Compared:** the hills with half and with a third under wood, and with a tree every 5.5 m and every 7.5 m; the study's pines against the bare trunks.

**The rule is wrong if** the pictures show any of these: rows or an even grid; no edge to point at from 100 m; a hill wood that reads as single trees, or in whose full turn most directions end within 15 m; crags and mountains, or any two others, that cannot be told apart at like relief; rocks strewn evenly rather than where it is steep; a tree on a tread, or within 4 m of the shack on either side of the edge; a rock that floats or is sunk by more than a third; a person on the slope hidden by boughs alone; a boulder that seems to cover more than its body does. In the film: a plant first seen nearer than 95 % of the view's distance.

## 6. What is measured before building in earnest
On the reference machine, as pairs with and without plants. The first two can use the trial's branch; the rest wait for the try-out of M6.

| What | Bound |
|---|---|
| Plants alone, GPU p99, thickest hill view, measured and shipped view, by day and by night with a beam | target 1.0 ms; the owner is asked with the result |
| Every held scene, and the lit near crowd in that wood | the limits in force: terrain, actors, frame 14 ms, main thread 8 ms at p99 and none of its systems over 3 ms |
| Making a column, and the client picking what to draw | reported |
| Near and far mobs in a hill wood, walking and looking for a player through its trunks, the whole tick, replay, downlink | the tick's 8 ms, the far tier's 1 ms, 500 kbit/s; delay and distance walked are reported too |

## 7. What the owner said to the pictures
On 2026-12-25, having been shown the trial's second round (shelf, `woods-and-rocks/woods-and-rocks.ask.json`):
1. **How much wood:** as in the trial. Half of the wooded hills, a tree every seven steps.
2. **Which trees:** bare trunks, so that what looks like cover mostly is cover.
3. **The countries can be told apart:** yes, enough to go on. "It does need continued work to make more featureful and distinct, but for now, it sufficiently distinct." That work goes on beside this task (backlog).
4. **Cars:** every trunk stops one, for now. What a crash does to the car is still open.
5. **Who breaks trees and rocks:** zombies and players, both from the start. Here the owner goes further than was recommended, which was zombies alone at first. Tools, and what felling gives, can come later. None grows back.
