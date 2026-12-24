# Design: the bound of a map square

What the map is and why stands in DESIGN-map.md of slice/faceted-ground. This says what one square of it may cost at most, how the worst is made small, and what pace follows.

Each claim is marked: **proven**, **counted** (a program went through all cases, or ran the rules), **seen** (sampled, so no bound), **estimated** or **guessed**. "The counts" are from the sketch, changed to the rules below.

Lengths are in metres, or in voxels of half a metre where said. A *land* is one reading of the ground before places and roads: seven noises and the blend of countries. Nearly all the time goes there.

## In short
- A square costs **at most 251 000 lands**, with every other kind of work capped too. The old estimate, some 3.7 million, was no bound.
- The costliest square found costs 32 802, so the bound lies more than seven times over the worst we know.
- **The pace has to be a square every 3 ticks, there after 9,** or faster, if eight who join at once are to stand on ground within the 5 s that a request for a seat lives. **It is every 2, there after 6:** the slowest squares found hold that on the reference machine.
- **The pace is a target and no guarantee.** A late square makes the sim wait and changes nothing in the world.
- The slowest square found takes 24 ms on the reference machine. One at the bound is priced from those found, not measured: 185 to 297 ms.

## The rules that keep it small
**1. One octagon says where a road counts.** It lies round the link's straight line. Its corners, along the line and across it in voxels, are (−128, ±80) and (448, ±384), and the same from the other end. A link under 896 long has its peak in the middle, on the same slant. The corners are kept in 256ths.
- *A square lists a link* if the octagon and the closed square have a point in common. Both are convex, so the test looks for a side of either that has the other wholly beyond it, in whole numbers only. A side of the octagon under a voxel long is passed over: the corners are rounded one by one, which can turn so short a side the wrong way, and leaving a side out never keeps a square out.
- **A road does nothing at a node 127 voxels or more from its middle, neither to the height nor to the depth.** That is one rule: no bank, no roughness, no bore. The octagon holds every point nearer than that to any road its link may have. So a node that a road shapes always finds the road in its square's list, and two squares agree on their border, in height and in depth. **Proven.**
- *A bore needs the rule said,* since its formula has a value however far off the node is, and could lessen a depth far under the ground. Leaving it out takes no room away: at 127 voxels its wall's value is over 450 voxels of rock. In the counts, bores changed the depth at 8206 nodes that far off or farther before the rule, and at none of the same 35 435 with it. On 5954 nodes of squares' borders beside bores, 3807 of them that far off, no two squares differed in either.
- *The 64 m are fixed.* Only the bank inside them may change.

**2. The bank ends inside them by its own formula.** It rises as DESIGN-map.md has it as far as the road may be cut. Beyond, its steepening is multiplied by R / (R − s), where s is the way since then and R the way left to the 127 voxels. So it grows past any height before the limit, and has met the land there, whatever the land. **Proven by construction.** What it cannot promise is that a bank in very steep land can be walked. In the counts, 144 of 12 360 facets near roads are over 50° in the roughest country, for 142 before and 855 without roads. With the game's own content nothing changed.

**3. Ties are broken by an order that ends.** Links are ordered by length, then by the farther of their two squares, then by the nearer one. "Farther" goes by x² + z² of the square's numbers, then by x, then by z. A link falls if both other sides of some triangle come before it.
- *Every place stays joined.* Lengths squared are whole and not negative, and only finitely many squares lie before any square. So no chain of ever earlier links goes on for ever. Take any two places. Either their link stands, or two earlier links go round it by a third place, and the same holds for each of those. That ends, so a way is left. **Proven,** with no edge of the world needed.
- No triangle is left, and two links leave a place at more than 60°.
- *What may rule a link out has to be found by this same order.* A search that first sorts the places round one by distance and square, and looks only at those before, misses one of equal length. Then one end keeps a link that the other drops. The sketch did that. Now both ends agree: **counted** on five kinds of grid full of equal lengths, near the start and far out, and on 12 seeds of real places.
- An order by the squares' plain numbers, as first drafted, fails: on a grid of equal lengths it pushes the one link between two columns down without end. That grid is a test.
- *The way that is left may be long.* On that grid far from the start, columns are joined only by way of the start's own rows. It takes a whole land of equal lengths, which drawn places do not make.

**4. A link may try 500 m of tunnel in all,** over its kinds and both tries of each bore.
- The length is the curve's own, from above: over each eighth of a stage, the mean of the line's speeds at both ends, rounded up. The slope is linear between, so the true length is never more. **Proven.**
- *One rule for growth:* a bore grows as far as its run, its 250 m and what is left of the 500 allow. If not even the least it must have fits, the bore fails, and with it the kind.
- What is tried is kept in 256ths and taken off before the test, whether or not it holds.

**5. Rock is asked for as a whole layer of cells, and a tunnel is 18 m long at the least** ("Tunnels").

| Main roads broken | Seeds 5–22, of 576 | 35–58, of 768 | 29–34, of 192 | Of all 1536 | Tunnels on 5–22 |
|---|---|---|---|---|---|
| The sketch's rules | 59 | 78 | 13 | 150 | 114 |
| All rules, but tunnels from 12 m | 59 | 80 | 13 | 152 | 109 |
| **All rules** | **59** | **82** | **13** | **154** | **99** |
| From 12 m, with 21 voxels at the nodes for the layer, as first drafted | 60 | 79 | 13 | 152 | 104 |

**Shown wrong if** a count passes its cap, if a node differs between two squares' lists, or if the rules lose more than 1 in 100 main roads on seeds not used here.

### What was weighed and left out
- **A store of roads that squares share.** It helps memory and the mean, and nothing for the worst: a square asked for first finds it empty. To be free of build order it would have to be keyed to ticks. Memory no longer needs it.
- **Fewer or cheaper points for the cover.** Every node over a bore makes facets, so leaving one out needs a bound on how far the land bends between nodes. The 500 m cap the same cost.
- **Work kept in steps over several hand-outs.** The total and the wait stay. It is the reserve if one square outlasts its ticks.
- **Remembering noise at the slow cells' corners,** as today's `PointReader` does. It changes no result and may save the most time per land. It stays out while a pace of 2 holds without it ("The pace").

## The bound
### Links
All of this rests on every square having a place, 160 m clear of its edge.

- **A link joins squares that are 1 apart, 1 and 1, or 2 and 1,** and none is longer than **1882 m**. Proven by a branch and bound over where the two ends may lie, which the core's tests run in whole numbers. Divided down to 1 m it gives 1870 m, so 1882 m has some room. Free placing reaches 1866 m.
- So a place has **16 squares** to look for partners in. What rules a link out is sought in the 24 squares round it.
- A link has 10 to **59 stages** of 60.9 to 67.2 voxels.
- **At most 25 links shape a square.** 44 pairs of squares can hold one, by the same program and with the octagon of rule 1, taken one voxel wider for its rounding:
  - with the place in the square itself: 16 pairs, and at most 5 links, since they leave it at over 60°
  - between two of the eight places around: 20 pairs, and at most 12 links, since a plane graph without triangles on 8 points has 2 × 8 − 4
  - from the four places two squares off along an axis: 8 pairs, so 8 links
- **How near one comes:** free placing finds 12, and seeds find 8 in 13.5 million squares.

### What is asked for
Counted over the 44 pairs and the 16 positions in a region, from the rectangles the generator goes over:

| | At most |
|---|---|
| Places worked out | 621 |
| Places whose links are asked | 388, all inside the main roads' windows where those are most |
| Places whose size is settled | 77 |
| Pairs of towns, each a window of 10 × 6 squares | 22 |

For a tunnel, that is the box of its link's ends and one square on, since 210 m of reach pass a place's 160 m. Two squares more are for origins of links, one for places' reserves.

### Work, for the worst square

| Part | Cap | Lands |
|---|---|---|
| Places | 621 × 25. The 25 are the sketch's 135 noises, rounded up for the blend and the spacing, which is kept with the place | 15 525 |
| Ways | 25 links × 1692 lanes | 42 300 |
| Cuts | 25 × 473 tests × 3, read once for every kind | 35 475 |
| Tunnel walls | 25 × 473 × 2, the same | 23 650 |
| Tunnel cover | 25 × 4600 nodes kept | 115 000 |
| Lone buildings | 256 plots × (1 + 4 spots × 18 nodes) | 18 688 |
| **Sum** | 250 638, **rounded up** | **251 000** |

| Other work | Cap | |
|---|---|---|
| Nodes shaped | 115 000 for covers, each by one road and nine places, and 18 432 for lone buildings, each by the whole list | 134 000 |
| Nodes looked at for covers | 25 × 6500 | 162 500 |
| Search steps | 25 × 1692 lanes × 13 moves | 549 900 |
| Links looked through for those near a tunnel | 25 × 473 × 140 | 1 655 500 |
| Tests against links near a tunnel | 25 × 473 × 94 | 1 111 550 |
| Tests against reserves | 25 × 473 × 42 | 496 650 |
| Heights held against the land | 25 × 473 × 3 kinds × 4 passes | 141 900 |
| Third places for links | 388 × 16 × 24 | 148 992 |
| Main roads | 22 × (60² to pick the next + 232 links looked along, those out of the window masked before) | 84 304 |

The 94 are the most links between 7 × 7 squares, 2 × 49 − 4. The rest are products of counts above. All **proven or counted**. None hangs on which of two equal links stands: the pairs and the rectangles take every link that some placing allows. On the grids of equal lengths the generator's own links stay under them: 84 of the 94, 208 of the 232 and 8 of the 25.

**The nodes of a cover.** The strip of a bore reaches 28 voxels to each side for the widest road.
- *How they are gone over.* The road leaves its axis by at most 27.7°, so every column of nodes, taken across the axis's longer part, meets the line once. From there one walks both ways to the first node out of the strip. The distance only grows on that way. The mouths' own normals cut the column first, a voxel before the mouth, so that no node at one is lost to a rounding: which nodes are behind it, the road says, as it does for a column's bore. Only the bore being tried is asked. So **no node is visited twice, and nothing is remembered.** The counts compared it with a search of the whole box, for every bore tried on three seeds: the same nodes.
- *Kept.* Each node owns 4 × 4 voxels, none over 2.83 from it. These squares are disjoint, and lie in the strip grown by that much, which is 62.2 wide with a quarter voxel for error. A strip along a bent line has the area of a straight one, as long as the bend's radius, 232 voxels, is the greater. So a bore of length ℓ keeps at most (ℓ + 6.74) × 62.2 / 16 nodes: **1970** for 500 voxels, and 4517 for the 1000 a link may try in at most 24 bores. The table has 4600. The most found for one bore is 1742.
- *Looked at.* Two more for each column, some 670 columns, and a voxel's width before each mouth: 6228. The table has 6500.
- *The nearest point on the road* is found in **three** steps, not two, each started on the road: from the last one's point, held between the road's ends. It is then under **0.1 voxel** off along the link for a spot no farther than 30.83 voxels from the middle, the strip and a node's own reach. **Proven:**
  - Along the link the middle is g(x). Its slope is at most s = 0.526, and its bend at most M = 16 / 61², since a link's stage is 61 voxels or more and a way turns by a lane a stage at most.
  - The first guess, the spot's own place along the link, is at most 30.83 × s / √(1 + s²) = 14.4 from the nearest point.
  - A step is x − F′(x) / (1 + g′(x)²), F being half the squared distance. It multiplies the error e by at most M (30.83 + 1.5 s e): under 0.19, 0.15 and 0.14, which leaves 2.7, 0.39 and 0.055. Holding a point to the road brings it no farther from the nearest, also where that is an end.
  - Lengths are floored to 256ths and the curve is read at 4096ths of a stage. That adds under 0.045.
  - Farther out nothing is promised. The bank there shapes ground that no rule measures, and every square finds the same, from the same road in the same whole numbers. Lone buildings do ask it farther out ("Lone buildings").

### Memory
- **A list** is 12 560 bytes, a lone building 12 of them, and 1059 lists 13 MB. A list may not pass 19 800, which the core asserts.
- **A worker's scratch,** of fixed size:

Its cap is **61 494 bytes**. The table counts the builder and the two stack buffers named in it. **Measured:**

| Buffer | Entries | Bytes | Used again |
|---|---|---|---|
| Places | 621 × 24 | 14 904 | |
| Where a square's place is kept | 27 × 27 × 2 | 1 458 | |
| Links and which are main | 388 × 4 | 1 552 | |
| Towns | 43 × 6 | 258 | |
| Windows sought | 22 × 6 | 132 | |
| One window's search | 60 × 10 | 600 | by each of 22 |
| Links of the square | 25 × 32 and a count | 808 | |
| Land on the lanes | 60 × 33 × 4 | 7 920 | by each link |
| Costs, this stage and the next | 2 × 33 × 5 × 8 | 2 640 | by each link |
| Ways back | 60 × 33 × 5 | 9 900 | by each link |
| Tests: low and high | 473 × 8 | 3 784 | by each link |
| Tests: over the walls, length, alone | 473 × (4 + 4 + 1) | 4 257 | by each link |
| Lines of heights | 2 × 60 × 4 | 480 | by each kind |
| Links near | 140 × 24 | 3 360 | by each link |
| Reserves near | 42 × 16 | 672 | by each link |
| Lengths, counts and padding | | 187 | |
| **The builder** | | **52 912** | |
| On the stack: the places round a square while its partners are sought, as offsets | 24 × 8 | 192 | by each place |
| On the stack: a place's main roads while its lean is worked out, and which are main | 16 × 8 + 2 and padding | 132 | by each end |
| **Sum** | | **53 236** | |

Left out are the small arrays on the stack, and what the compiler puts in a frame. The most of them that lie together is 192 bytes, as a square's links are listed: an octagon's eight corners (128) and under them a box's four (64). Under a cover's test a bore's two mouths (80), the bores through a column (32) and a land's countries (64) are 176, and under a lone building's floor its five points (80) with the same two.

The links kept for a road's tunnels are those with both ends within the squares its tunnels can reach, at most 72: a plane graph without triangles, so 2 × 72 − 4 = 140. A test of one point counts only those with both ends within three squares of it, at most 94. A cover has no buffer. Lone buildings read the finished list.

### What content can raise, and what is refused

| Key | Raises | Refused at load |
|---|---|---|
| `countries` | cost of a land: one distance each | more than 8 |
| `roads` `half_width` | the cover's strip | over 7 voxels, or under 4 |
| `roads` `tunnel` | one strip | over 250 m, or under 18 m and not nought |
| `roads`, their number along `else` | bores tried, passes over the tests | more than 3 |
| `roads` `cut` | nothing, but the bank needs room to steepen | over 27 m, which leaves it 16 m |
| `roads` `rise` | nothing, but a tunnel's floor lies under its walls | over 22 % on a road with a tunnel ("Tunnels") |
| `way` | nothing: the corridor holds a road whatever it costs | sums that leave the numbers' room |
| `spacing` | places asked | what can pass 1344 m |
| `level_radius` | nothing | over 160 m |
| `lone_density` | plots drawn | over one a plot |
| `lone`, its number | nothing: the odds' running sums are worked out at load, for each country | more than 16 |
| `lone` `sides` | nothing: a door and five points are read | a side over 48 m |

- **The ground stays in the world,** so no generator clamps it. The land is a blend of the countries', and banks only hold it between heights of it. So the lowest land of any country less the largest bumps and push of any, and the highest land plus the same, are held inside the world's heights: a place may stand at one country's height under another's push.
- **48 m for a lone building** leaves 24 places to draw from along a side of its plot. It also keeps every road that may be in its way within 127 voxels of its middle, and so in the list.
- **A country whose odds are all nought** has no lone buildings. That is settled at load, so no draw divides by nought.

The squares' size, the stage, the lanes, the octagon, the 500 m, four bores and four spots stay in the generator. Each is a factor of the bound.

## The costliest square
The generator's own counts over 1600 squares of each of eight seeds, every one worked out in full: under nine contents, then under the costliest of them changed one key at a time, two rounds, within what loads. A lone building of 48 m is asked for on every plot.

A content with one country is held and timed with eight, each that same land at a home of its own. The land and every count stay, and a spot's country costs the eight distances that it costs at the most.

| | Lands | of them lone | covers | places |
|---|---|---|---|---|
| **The roughest country everywhere, no price on a climb's steepness, cut 27 m, seed 1, square (138, 129)** | **32 802** | 5 712 | 10 875 | 8 600 |
| The roughest country everywhere, seed 1, square (103, 126) | 28 260 | 6 301 | 6 181 | 8 450 |
| Five countries, places and roads as the game has them, seed 4, square (127, 135) | 25 064 | 6 988 | 1 768 | 8 950 |

- So the worst we can build lies **more than seven times under the bound**. The bound's parts exclude each other: most links are short, few want a tunnel, and fewer use their 500 m.
- **No other row comes near its cap either.** The worst found, of the cap: places 396 of 621, lone lands 8274 of 18 688, main road work 33 444 of 84 304, third places 43 139 of 148 992, cut lands 5208 of 35 475, way lands 5895 of 42 300, nodes shaped 16 332 of 134 000, search steps 61 713 of 549 900, cover lands 10 875 of 115 000, nodes looked at 12 550 of 162 500, wall lands 1340 of 23 650, link tests 42 244 of 1 111 550, heights held 4977 of 141 900, links looked through 52 952 of 1 655 500, reserve tests 8360 of 496 650.
- **For timing,** `costliest` of the core's map holds 32 named squares: of those the search kept, the ones that take the reference machine longest, the slowest first. Neither lands nor a row near its cap picks them, since every kind of work has its price. The suite builds the first three, and step 6 holds all 32 against their rows.
- It is a search, so a worse square may exist. "Measuring" says what one would do.

## The pace
A square is handed out every P ticks and is there after K = 3P. **One worker makes squares and nothing else, and at least one other makes chunks. The slice owes that:** today all workers take from one queue. By the slice's proof a square is there within 4P + K for one player and 32P + K for eight. Standing on chunks takes 9 and 40 ticks more, if joiners get all six chunks a tick.

| P, K | P in time | One: square, standing | Eight: square, standing | Eight within 5 s (150 ticks) |
|---|---|---|---|---|
| 10, 30 (now) | 1/3 s | 70, 79 | 350, 390 | no |
| 5, 15 | 1/6 s | 35, 44 | 175, 215 | no |
| 4, 12 | 2/15 s | 28, 37 | 140, 180 | the square only |
| **3, 9** | **1/10 s** | 21, 30 | 105, 145 | **just** |
| **2, 6** | **1/15 s** | 14, 23 | 70, 110 | **yes, 1.3 s to spare** |

- **It has to be 3 and 9 at the slowest.** That leaves 5 ticks for everything else in a join, so 2 and 6 is the aim.
- **It is a target.** The waits hold while squares are there in time. If n squares that each take S come one after the other, the last is late by n × S − (n − 1) × P − K. One alone is late only past K.
- **Measured** on the reference machine, over the slowest 32 squares of all the search kept: at P = 2 the slowest alone took 24.12 ms of 66.7, the latest was there 24.22 ms of 200 after its hand-out, and none of 160 was late. Every slower pace held too, at the same times. A first run, over the 24 squares with the most lands and the worst of eight other rows, gave 23.89 and 24.17 ms. A land took 326 ns under a map of eight countries, 233 under five and 125 under one (medians).
- **Worked out from prices, not measured:** a square at the bound takes 297 ms by the prices, and 185 ms crudely. At P = 2 one such square would make the sim wait 97 ms by the first and not at all by the second, and 32 in a row 7.2 s and 3.6 s. We know of no such square, let alone 32.
  - The prices are rough. The fit gives nodes shaped, reserve tests and third places a price of nought, which they cannot have, so other kinds carry their time. It is off by 0.8 ms (root mean square) over the kept squares, and by up to 4.8.
- The table of squares stays at 1059, since K/P stays 3. Mobs' squares come five times sooner than at 10.
- If neither fits, the seat has to come before the square, or the patience grows. The first is the slice's, the second the owner's.

## The ground at a node
One function in whole numbers, in two halves, because height enters only at the end:

1. **`foot(list, x, z)`**: the land, then what places and roads make of it, and for each bore over this node whose road's middle is nearer than 127 voxels, its floor's height and the distance to its wall. It does not know y.
2. **`depth(foot, y)`**: the lesser of the ground less y, and each bore's value. A few subtractions.

A single point calls both. A chunk keeps the feet of its columns. The cover's test calls the same two.

**A place's bank** is DESIGN-map.md's as far as 176 m past its level ground. From there it steepens as a road's bank does past its cut, without bound toward 256 m, where the place stops counting, so it has met any land before that. Content's land decides how far apart a place and the land beside it lie, and no load check has to narrow it for this.

**Where two level parts overlap,** the node takes the mean of the roads' heights, each weighed by how far inside its own edge the node lies. Roads that share a place have its height until they have left its ground; some still lie over each other after that, at different heights. Along either edge the other road's height then holds, so no step is left there. Keeping such roads level until they have parted was tried and costs more roads than the fold is worth: over seeds 1 to 3, 93 of 7564 broke off.
- *Not promised:* how steep the blend is across. It is **measured** for the game's own content and **not proven** for any. On seeds 1 to 8, over 13 448 squares, 403 208 nodes lie on two level parts, all of roads that share a place. At 19 of them the heights differ, by a quarter voxel at most, and no facet of a tread passes its bound. Three facets of level parts beside the treads do, at two of those nodes.
- *Two roads can be built that make it steep.* At one node where 3.6 voxels lie between them, the facet across is 90 % without the blend and 4 % with it, and 28 % a few nodes farther into the overlap. Where the same two are 13 voxels apart it is still about 90 %. At a corner where the two edges cross, one road's height meets the other's whatever the weights.

**What the cover's test reads** is one road and the **nine places round the node's own square**, as the finished list has them. Places' banks reach 256 m past their ground, so a tunnel clear of reserves is not clear of them. Other roads are left out, and that is proven: a tunnel's middle lies 158 voxels or more off every other corridor, the strip reaches 28 and a road 127, which is 155. A test compares the cover's ground with the finished list's.

| | Noises | Roads looked at | Then |
|---|---|---|---|
| A node | 8 | up to 25 by their octagon, few by their curve | 1 `depth` |
| A column, 25 nodes | 200 | the list once for the column, then what is left of it | – |
| A chunk, 125 nodes | the column's | the column's | 125 `depth` |

The sketch's column took 12 µs beside 10 to 11 for today's (build host, medians), with the longer list.

Positions are 256ths of a voxel from the square's own corner, so they fit 32 bits wherever the square lies, and products take 64.

## Tunnels
**A whole layer of rock.** A cell of the lattice whose corners are all rock is rock right through, because the field is linear inside it. Call a node *room* if a bore makes it air, and *open* if it lies at or over the ground. If no open node lies within two nodes of a room node, along any axis, then every cell that touches the room's cells from outside has only rock corners. That is a closed layer of cells, 2 m thick, and no way leads through it. **Proven, with no sampling,** and whichever way a cell is cut into tetrahedra.

**The rule at the nodes** that gives it: a node's ground lies over

    floor4( h + 12 + 13 × rise ) + 8

in voxels, with h the road's height at its nearest point, `rise` the kind's steepest slope, and floor4 the next node down.
- Two nodes away is 11.32 voxels at most. The nearest point then moves by 12.6 along the road at most, by the bend and both errors, so 13 covers how much higher the room there may be. Room nodes end at the next node down from h + 12, and two nodes more are 8.
- It is asked at each node up to 19 voxels past the tread's edge whose nearest point lies a voxel or more behind the mouths. So the layer is whole round all of the room that is **7 m or more behind a mouth**. Out of there one gets only through a mouth or within those 7 m.
- **So a tunnel is 18 m long at the least.** The old least, 12 m, was 4 m behind each mouth and two cells between. With 7 m nothing is left between, and the promise would be empty. All along the road: the rule starts a voxel behind a mouth along the straight line, which the road leaves by up to 27.7°, so up to 1.13 voxels of road; the layer is whole from 12.6 more, 13.73. A stretch holds a whole cell of the room, wherever the lattice lies, if it is 8.49 voxels long: 6 × √2, for a road at 45° to the lattice. That is **seen**, by a program over angles and places in the narrowest room; bends of 232 voxels' radius need no more. Twice 13.73 and 8.49 are 35.95. The length held to 36 is measured, at most 0.04 over the true one for a road that short, so the true one is 35.96 at least: 36 voxels are enough, with 0.01 to spare. *Counted:* 9 of 109 tunnels had no such cell with 12 m, and none of 99 with 18 m.
- *What 18 m cost:* two main roads of 1536, where 15 were allowed before the run, and ten tunnels of 109 on seeds 5 to 22.
- **Beside it stays the 4 m** that DESIGN-map.md asks: ground 20 voxels over the road, over the whole strip from a voxel behind the mouths. The layer follows from its own rule alone. In that first voxel the floor is already the bore's, so as far out as the room goes the ground may not lie under the road.
- *What the layer costs,* with tunnels from 12 m: five of 114 on seeds 5 to 22 and no main road there. The 21 voxels first drafted cost ten and one. The layer alone, without the 4 m, would leave 117. That is there if 2 m are thought enough.
- *Counted as well:* on the finished ground of 170 tunnels in three contents, all room nodes had their layer.

**The floor under the walls.** A bore's field falls four times as fast toward its wall as toward its floor, so the floor beside the tread is the road's own only while the wall's value there stays over the floor's. A facet's floor is its nodes' heights as long as every node of it has `4 × (7 − a)` at least what the floor lies under it, with a node at most a cell's diagonal, 4√2 voxels, past the tread, where `4 × (7 − 4√2)` = 5.37 voxels are left. That has to hold the 4 of a cell and the road's climb across it: at most rise × 5.66 / (1 − (w + 4√2) / 232) voxels on the inside of the tightest bend, w being the half width, and under 0.04 of rounding. **Proven:** 1.36 of 1.37 voxels at 22 % and 1.42 at 23 %, so a road with a tunnel climbs 22 % at the most. The game's steepest, dirt, is exactly that.

**The heights drawn again** lie no more than three quarters of the kind's `cut` over the land where the climb from the road's ends lets them, and never more than the whole `cut`, or the kind fails.

**The film of air** at the room's outline is **seen**, not bounded: up to 0.8 voxel in 1.5 million samples of straight bores, with some 3.9 m of rock behind it. Nothing rests on it now.

**Between test points.** A tunnel keeps 82 m from other corridors at its tests and needs 79. Tests lie under 9.31 voxels apart along the road, so no point is over 4.66 from one, and the distance to a corridor changes no faster than one moves. The 6 voxels are enough. **Proven** for test points in 256ths of a voxel, as the generator takes them.

**Bends** between places have a radius of 116 m at least, for the road's line and not for its facets. **Proven.**

## Lone buildings
**Off every road.** A building stands only where its middle lies farther from a road's middle than half the tread, its longer side and 8 voxels, and 16 more beside a road with a tunnel, so that it stays off the edge over a mouth.

**Over a tunnel, unlike the sketch.** The sketch lets any building stand over a road that is 32 m or more into a tunnel, judged at the nearest point of the road. A large building does not fit that:
- 64 voxels do not grow with the building. One of 48 m whose middle is 82 voxels in has a corner 14 voxels from the mouth.
- On a slanting road the nearest point can lie farther in than the building does.

So the middle itself, by its own place along the link's straight line, lies inside by more than the larger of 64 voxels and what it would keep beside that road. Every mouth, and the open road past it, is then as far off as a road beside the building would have to be. Up to 33 voxels a side the 64 are the larger. With the game's content none of 16 867 buildings differs.

**The nearest point far out** is proven for 30.83 voxels only, and this rule reads it farther out. It can only say too far. A building that is let in has its road's middle farther off, by that reckoning, than half the tread + side + 8. Its farthest corner lies √2 × half its side from its middle, the half rounded up, since the middle of an odd side is rounded down. It touches the tread if the true distance is under half the tread and that. So a touch takes an excess over 8 + side − √2 × half the side, at a true distance of 75 voxels at the most:

| Side | Excess it takes | At a true distance up to |
|---|---|---|
| 96, the largest | 36.1 voxels | 74.9 |
| 20 | 13.8 voxels | 21.2 |
| 3, which takes the least | 8.1 voxels | 9.9 |

The most `near` says too far, in voxels, by the true distance:

| Roads | Up to 21 | Up to 75 | Up to 127 |
|---|---|---|---|
| Real: 395, of the game's content and of the roughest country, 2 seeds of 100 squares each | 0.023 | 0.023 | 0.057 |
| Made: 798 | 0.020 | 0.020 | 0.077 |

- **The made roads** have 16 to 59 stages of 61 to 67 voxels. A stage moves at most two lanes aside, the most a way may, and that move changes by one lane at most from one stage to the next. They stay in the corridor and end on the straight line. 198 swing from one side to the other, turning every 2 to 12 stages; 600 take drawn moves, mostly the steepest, each held for one to six stages.
- **The 8 voxels written down before the run,** the margin alone, are less than any side takes, so they are bound enough. A first run passed them, with 22 voxels at 125 off, on made roads that turned from two lanes one way to two the other in one stage, which no way does.
- **This is measured, not proven,** since the made roads are a sample. The true distance is the least to points about a voxel apart on the road, which can hide less than 0.01 voxels of the excess from 21 off on.

## Not proven
- **That the bound, or 25 links, can be reached.** Neither has to be.
- **That a worse square than those found cannot be built.** It would cost a wait of the sim, as above.
- **How steep a bank gets** in land steeper than the game's own. It would cost a road one cannot walk away from in places.
- **That no lone building touches a tread,** as far as the nearest point far out goes ("Lone buildings"). It would cost a building that juts into a road.

## What content says, where DESIGN-map.md leaves it open
- **`crossroads`** states what an empty square's place is, `level_radius` and `asks`, since it is no entry of `places` and the generator has no numbers of its own for it. It is given whenever `places` is.
- **`sizes`** is each kind of place's chance in 256 on a square of that country. The rest is crossroads, so more than 256 in all is refused. One draw, taken along the places' names, picks among them.
- **`settled`**, 0 to 255, only says where in a square a place prefers to lie and which square has a region's centre. It does not scale the odds: two keys for one thing would leave neither readable.
- **The centre** outranks every `rank`, so none is taken away. `sizes` may list its kind too.
- **A road's `surface`** names a block.
- **`lone`** says `sides` and `odds` and no more, what the generator reads: storeys and blocks come with whatever stands a building up, and `worth` with loot tables, on the server's side. A list names a building's kind, so neither changes a list.
- **`lone` needs `places`,** whose level ground it keeps off. `lone` and `lone_density` are given together or not at all.
- **`lone_density`** is a whole number per km². A plot is 64 m, so its chance to ask is the number times 4096 in a million, and 245 or more, over one a plot, is refused.
- **Level enough** holds in 256ths of a voxel: no corner and not the middle lies more than 2 voxels over the floor or 3 under it. The floor is the ground before the door, rounded to a voxel.
- **`way`** is one set for all roads, since a road's way is sought before its kind is known. It is given whenever `roads` is. Beside DESIGN-map.md's costs it has `lean`, what any road pays for arriving at its far place off the straight line, by the lane and squared, or off the bend that a main road shares there: another game's roads may hold either harder or not at all. Each cost is at most 2²⁴, past which the sum of a whole way may leave the search's numbers.
- **Further limits, each for the arithmetic:** 1 to 8 kinds of place, `blend` at most 1024, `stretch` at most 1024, `fade` at most 2²⁰, `rise` 1 to 100 percent, `cut` at least 1.

## Where it goes
- **`core/src/world/map/`**, new: noise and countries, places, links, ways, tunnels, lone buildings, the ground at a node, and the square's list. A list is one value of fixed size. The builder owns its scratch and is made in a `Store`, as `Generator` is, so nothing is allocated after start.
- **The builder returns its counts** beside the list, one for each row of the two work tables. The tests need them, and a server's figures can show them.
- **`core/src/content/`**: the map's entry, resolved and range-checked beside `worldgen`'s, part of the structural identity. It names countries, places and roads. "Asphalt" is a key in deadvox's content.
- **Stays as it is:** `worldgen.rs`, its version, its pinned hash, the C interface, the workers' jobs and chunks. Nothing of the game asks for a square until the slice makes chunks from them. The slice then takes today's generator away.

## Measuring
On the reference machine, in step 6. Written down before the run:

- **What runs:** one worker for squares alone, as the slice will have it. Another makes surface chunks at the rate of eight who join. The 32 named squares, as many as eight players can ask for, are handed out one after the other, each at its exact tick: the n-th at n × P / 30 s. A square is built from nothing, and one that finds the worker busy waits.
- **Limit, from the pace:** every one of the 32 is there within K / 30 s of its hand-out, its waiting counted. And the costliest alone takes no more than P / 30 s, or a longer row than 32 would fall behind.
- **Each of the 32, once timed, is held against its row,** outside the timed span, and a difference voids the run. The suite builds only three, so a change to the generator could otherwise time other work under the same names.
- **The search's kept squares are all timed, once.** The search ranked them by lands, and lands do not say which is slowest, since a shaped node or a step has its price too. So each is timed on the thread's CPU, the least of three passes, `CASES` is the slowest 32 by those times, and what is above runs over them.
  - They are in the build host's scratch, all named `U-PZS647AMJC2QUWZG-step5-`. `pool-recount.tsv` has 2 849 squares, each with its content, seed, square and all 15 counts as the generator now makes them. `pool.tsv` and the round files (`nine-`, `r1-`, `r2-`) hold the counts from before the tunnel rule above, and `search.rs` is the program that built them.
  - **Left out:** of the 12 800 squares of each content, all but the 40 with the most lands and the worst in each row. They were cut by the counts from before the tunnel rule, which moved no square of the search's finds by 200 lands or more. A square that costs the same in every row under two contents is held under one, such as those of a one-country content under another `blend`.
- **It is disproved** by one square late in a run that the harness does not call void.
- **The pace is the smallest P of 2, 3, 4, 5 and 10 that holds.** If that is over 3, the slice's joining has to change.
- **Told beside it, and no limit:** what a land takes, under maps of eight, five and one country. From the kept squares' times and counts, a price for each kind of work, fitted with none below nought, every land being one kind whatever it is read for. Kinds whose counts rise and fall together over those squares (a correlation over 0.99) cannot be told apart and share a price. With these prices, the time of a square at the bound, and by the formula under "The pace" how long the sim would then wait, for one such square and for 32. Beside it the crude figure: 251 000 lands at the slowest time a land that any of the squares shows.
- The remembered noise corners come in if P = 2 fails.
