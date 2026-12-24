# Design: the bound of a map square

What the map is and why stands in DESIGN-map.md of slice/faceted-ground. This says what one square of it may cost at most, how the worst is made small, and what pace follows.

Each claim is marked: **proven**, **counted** (a program went through all cases, or ran the rules), **seen** (sampled, so no bound), **estimated** or **guessed**.

Lengths are in metres, or in voxels of half a metre where said. A *land* is one reading of the ground before places and roads: seven noises and the blend of countries. It is the unit of cost, because nearly all the time goes there.

## In short
- A square costs **at most some 250 000 lands**, for about 26 million noises (some 3.7 million lands) in the old estimate, which was no bound. It takes three new rules.
- The costliest square found by search costs 21 145, without lone buildings, which add 18 700 at most. So the bound lies between six and twelve times over the worst we know of.
- **The pace has to be a square every 3 ticks, there after 9,** or faster, if eight who join at once are to stand on ground within the 5 s that a request for a seat lives. We aim for every 2, there after 6.
- No time is measured yet. Whether the pace holds is for step 6 to say.

## The three rules that make it small
**1. A road shapes only ground near its own corridor.** A square lists a link if the link's hexagon, the corridor its road can lie in, comes within 64 m of it. The sketch took the link's box and 192 m. The hexagon ends in its places, 160 m inside their squares, and that is what the box lost.

**2. Ties are broken.** Links are ordered by length, then by the squares of their ends. A link falls if both other sides of some triangle come before it. The sketch kept links of equal length. With this no triangle is left, and two links leave a place at more than 60°, always. The graph still joins every place, since it holds the shortest tree in that order. The tallies of roads by kind, of broken main roads and of tunnels were the same on 42 seeds (counted).

**3. A link may try 500 m of tunnel in all,** over its kinds and both tries of each bore. A bore that no longer fits is not tried, and counts as failed. Without this one link may test 6000 m: three kinds, four bores, two tries, 250 m each.

| Budget | Main roads broken, seeds 5–22, of 576 | Seeds 35–58, of 768 |
|---|---|---|
| none | 59 | 78 |
| 750 m | 59 | not run |
| **500 m** | **59** | **79** |
| 375 m | 59 | 79 |
| 250 m | 61 | 82 |

**What each could break.** Rule 1: a bank that has not met the land 64 m past the corridor is cut off there ("Not proven"). Rule 2: nothing seen. Rule 3: a link in very steep country gets a lesser road, or none, where a tunnel might have been found late.

**Shown wrong if** the counts of step 5 pass the bound, if a node differs between two squares' lists, or if more than 1 in 100 main roads is lost to the rules on seeds not used here.

### What was weighed and left out
- **A store of roads that squares share.** It gives memory and the mean, and nothing for the worst: a square that is asked for first finds it empty. It costs a second table with its own rule for who may drop what. To be free of build order it would have to be keyed to ticks as squares are. Memory no longer needs it: a list is 20 KB.
- **Fewer or cheaper points for the cover.** Every node over a bore makes facets, so none can be left out without a bound on how far the land bends between nodes. The budget caps the same cost, and needs no such proof.
- **Work kept in steps over several hand-outs.** The total stays, and so does the wait. It would add a state that is kept between jobs. A late square makes the sim wait and changes nothing in the world, so there is little to win. It stays in reserve if one square outlasts its ticks.
- **69 roads, by both ends in 5 by 5 squares.** True under rule 1, and replaced by the 25 below.
- **Remembering noise at the slow cells' corners,** as today's `PointReader` does. It changes no result and may be the greatest saving in time per land. It is not counted on here. Step 6 decides whether it is needed.

## The bound
### Links
All of this rests on every square having a place, 160 m clear of its edge.

- **A link joins squares that are 1 apart, 1 and 1, or 2 and 1.** Never 2 and 0, 2 and 2, or 3. No link is longer than **1882 m**. (Proven by a branch and bound over where the two ends may lie, in floating point with a margin. It splits boxes until each is ruled out by a third square's farthest corner.) Free placing by search reaches 1866 m, so there is little left to gain.
- So a place looks for partners in **16 squares**. What rules a link out lies within two squares of each end, since three squares off is 2368 m at least.
- A link has 10 to **59 stages** of 60.9 to 67.2 voxels.
- **At most 25 links shape a square.** Only 44 pairs of squares can hold one (proven by the same program):
  - with the place in the square itself: 16 pairs, and at most 5 links, since they leave it at over 60°
  - between two of the eight places around: 20 pairs, and at most 12 links, since a plane graph without triangles on 8 points has 2 × 8 − 4
  - from the four places two squares off along an axis: 8 pairs, so 8 links
- **How near one comes:** search with freely placed points finds 12. Seeds with flat content reach 8, in two of 13.5 million squares, and the 2000 squares worked out in full reach 6. So 25 is loose by about two. A closer proof has to use where the links cross, and we did not try.

### Work, for the worst square

| Part | Cap | Lands | How we know |
|---|---|---|---|
| Places | 580 squares × 25 | 14 500 | Counted over the 16 positions in a region: links and their ends, crossroads, towns, the windows of main roads. 25 is the sketch's 135 noises, rounded up for the blend |
| Links | 388 places × 16 partners × up to 24 thirds | – | Counted; whole numbers only |
| Main roads | 22 pairs of towns, windows of 10 × 6 squares | – | Counted; at most 116 links in one |
| Ways | 25 × 1692 lanes | 42 300 | Proven from 59 stages, 33 lanes and 2 lanes a stage |
| Search | 25 × 19 399 steps | – | Counted for 59 stages; no land |
| Cuts | 25 × 473 tests × 3 | 35 475 | Proven: 8 tests a stage. The land is read once and holds for every kind |
| Tunnel walls | 25 × 473 tests × 2 | 23 650 | The same |
| Tunnel cover | 25 × 4500 nodes | 112 500 | Proven, below |
| Links near a tunnel | 25 × 473 tests × 94 links | – | Proven: ends in 7 × 7 squares, 2 × 49 − 4. About 1.1 million tests of six half-planes |
| Lone buildings | 256 plots × (1 + 4 spots × 18 nodes) | 18 700 | Counted from the rule: a door and five points, three nodes each |
| **Sum** | | **247 000** | |

**The nodes in a strip.** Each node owns a square of 4 × 4 voxels, and none of it lies over 2.83 from the node. So all of them lie in the strip grown by that much, and the nodes are at most its area over 16. The strip over a bore is 56 voxels wide, so a bore of length ℓ, along the road's own curve, has at most (ℓ + 5.66) × 61.66 / 16. That holds for bent strips too, because what the outside of a bend gains the inside loses. With 1000 voxels to try and at most 24 bores (three kinds, four, twice) it is 4377. The nearest point on the road is found in two steps and may be off by 0.48 voxel at each mouth, which adds 89. The table takes 4500.

**A road's own length** is at most 1.13 times its axis, since it leaves it by at most 32 voxels in 60.9. The budget counts metres along the road, so the cover does not depend on that figure.

**Nodes shaped,** which means a place's ground and banks put on the land: 112 500 for covers, each against one road and its two places, since a tunnel is alone in its rock, and 18 500 for lone buildings, each against the square's list.

### Memory
- **A list:** 25 roads × 608 bytes, nine places × 56 and 256 lone buildings × 16 are **19 800 bytes** at most, for 86 232 without lone buildings. The table of 1059 is 21 MB, for 91.
- **A worker's scratch:** 580 places, 388 × 5 links, one search's 60 × 33 × 5 marks, one strip's 2200 nodes. Some 150 KB (estimated), and of fixed size.

### What content can raise, and what is refused

| Key | Raises | Refused at load |
|---|---|---|
| `countries` | cost of a land: one distance each | more than 8 |
| `roads` `half_width` | the cover's strip | over 7 voxels, or under 4 |
| `roads` `tunnel` | one strip's scratch | over 250 m |
| `roads`, their number along `else` | bores that may be tried: some 200 nodes a link for each kind | more than 3 |
| `roads` `cut`, `rise` | nothing here, but see "Not proven" | a bank that does not end in 64 m |
| `way` | nothing: the corridor holds a road whatever it costs | sums that leave the numbers' room |
| `spacing` | places asked | what can pass 1344 m |
| `level_radius` | nothing | over 160 m |
| `lone_density` | plots drawn | over one a plot |
| `lone` `sides` | points read stay five and a door | larger than the plot |

The squares' size, the stage, the lanes, the 500 m, four bores and four spots stay in the generator. Each is a factor of the bound.

## The costliest square
**By seed and content, as far as searched:** 12 800 squares under each of nine contents, the 400 with the most metres of links worked out in full.

| | Lands | Links | Tunnel tried |
|---|---|---|---|
| Median of 2000 cold squares, sketch's content | 11 600 | 3 | 0 |
| Most of those | 17 700 | 6 | 572 m |
| **Costliest found: the roughest country everywhere, seed 7, square (113, 100)** | **21 145** | 5 | 894 m, 13 bores |

- Lone buildings are not in these figures. With one on every plot, in country too steep for any of the four spots, they come to at most 18 700 more. So the worst that can be built is at least 21 000. With them it is some 40 000 (estimated), **six times under the bound**.
- The bound is not reached because its parts exclude each other: most of a square's links are short, few links want a tunnel, and fewer still use their 500 m.
- **For timing,** step 5 repeats the search on the real generator, with lone buildings, over seeds and contents inside the ranges. It keeps the costliest as a named case.
- That is a search, so a worse square may exist. Hence the second limit under "Measuring".

## The pace
A square is handed out every P ticks and is there after K = 3P. One worker makes squares and one is left to chunks. So a worker keeps up if the worst square fits into P ticks. By the slice's proof a square is there within 4P + K for one player and 32P + K for eight. Standing on chunks takes 9 and 40 ticks more, if joiners get all six chunks a tick.

| P, K | Worst square may take | One: square, standing | Eight: square, standing | Eight within 5 s (150 ticks) |
|---|---|---|---|---|
| 10, 30 (now) | 333 ms | 70, 79 | 350, 390 | no |
| 5, 15 | 167 ms | 35, 44 | 175, 215 | no |
| 4, 12 | 133 ms | 28, 37 | 140, 180 | the square only |
| **3, 9** | **100 ms** | 21, 30 | 105, 145 | **just** |
| **2, 6** | **67 ms** | 14, 23 | 70, 110 | **yes, 1.3 s to spare** |

- **It has to be 3 and 9 at the slowest.** That leaves 5 ticks for everything else in a join, so 2 and 6 is the aim.
- **What we expect:** the sketch's million noises took some 40 ms on the build host. At that rate 40 000 lands are some 11 ms and the bound some 70 ms, and the reference machine is perhaps 1.6 times slower. That is a **guess**, and it favours 2 and 6.
- The table of squares stays at 1059, since K/P stays 3. Mobs' squares come five times sooner than at 10.
- If neither fits, the seat has to come before the square, or the patience grows. The first is the slice's, the second the owner's.

## The ground at a node
One function in whole numbers, in two halves, because height enters only at the end:

1. **`foot(square, x, z)`**: the land, then what places and roads make of it, and for each bore over this node its floor's height and the distance to its wall. It does not know y.
2. **`depth(foot, y)`**: the lesser of the ground less y, and each bore's value. A few subtractions.

A single point calls both. A chunk keeps the feet of its columns. The cover's test calls the same two with a list of one road and its two places. A tunnel is alone in its rock, so that gives what the finished list gives, and a test compares the two.

| | Noises | Roads looked at | Then |
|---|---|---|---|
| A node | 8 | up to 25 by their hexagon, few by their curve | 1 `depth` |
| A column, 25 nodes | 200 | the list once for the column, then what is left of it | – |
| A chunk, 125 nodes | the column's | the column's | 125 `depth` |

The sketch's column took 12 µs beside 10 to 11 for today's (build host, medians). That was with the longer list.

Positions are 256ths of a voxel from the square's own corner. So they fit 32 bits wherever the square lies, and products take 64.

## Tunnels: what the proofs ask of the code
- **Between test points.** A tunnel keeps 82 m from other corridors at its tests and needs 79. Tests lie at most 8.4 voxels apart on the axis, so 9.5 along the road. No point is over 4.75 from a test, and distance to a corridor changes no faster than one moves. So 6 voxels are enough, with 1.25 left for rounding. **Proven, but only if the test's point is worked out in 256ths.** The sketch rounds it to whole voxels twice, and that may cost 2.8.
- **The film of air** at the room's outline comes from drawing the field straight across cells. The cover is therefore asked for **one voxel more at the nodes**: ground at least 21 voxels over the road, not 20. Then:
  - rock behind the film is 8.5 voxels up and 13.3 sideways at least, where 8 are asked. Seen in 1.5 million cases with only half a voxel more, so one voxel is on the safe side.
  - the film is under 0.8 voxel. What the sampling leaves out (the road's bend in height and in plan, and its nearest point) adds under 0.17. So a test allows **1 voxel, half a metre,** and never counts it as rock.
  - it costs one main road of 576 on seeds 5 to 22 and none of 960 on seeds 29 to 58. Three voxels more would cost nine of 576, and 15 of 768 on seeds 35 to 58.
- **Bends** between places have a radius of 116 m at least. Proven: a way turns by at most one lane a stage.

## Not proven
- **That a bank ends within 64 m of its corridor.** No seam can come of it, as both squares cut it off alike. But the land may have a step there. It takes a bound on the land's slope from `octaves` and the blend, and a refusal in `cut` and `rise` by that slope. If no useful range is left, the bank has to steepen sooner. Step 3 settles it before its code is reviewed. A wider filter would cost links instead: with 96 m the 44 pairs have to be counted anew.
- **The film's two figures** are sampled. Splitting the cell, the direction and the slope into boxes, as for the links, would prove them. We hold that not worth it while every bore is tested on its own nodes and each test run follows rays from the outline.
- **That 25 links can be reached,** or the bound at all.
- **The branch and bound for links ran once in scratch.** Step 2 brings it in as a test, in whole numbers, so that it breaks if someone changes the margin or the filter.

## Where it goes
- **`core/src/world/map/`**, new: noise and countries, places, links, ways, tunnels, lone buildings, the ground at a node, and the square's list. A list is one value of fixed size. The builder owns its scratch and is made in a `Store`, as `Generator` is, so nothing is allocated after start.
- **The builder returns its counts** beside the list: lands, steps, nodes, links and metres tried. It is a few additions a strip. The tests need them, and a server's figures can show them.
- **`core/src/content/`**: the map's entry, resolved and range-checked beside `worldgen`'s, part of the structural identity. It names countries, places and roads. "Asphalt" is a key in deadvox's content.
- **Stays as it is:** `worldgen.rs`, its version, its pinned hash, the C interface, the workers' jobs and chunks. Nothing of the game asks for a square until the slice makes chunks from them. The slice then takes today's generator away.

## Measuring
On the reference machine, once, in step 6. Written down before the run:

- **What runs:** one worker builds the costliest named square from nothing, over and over, while another makes surface chunks at the rate of eight who join. The kept figure is the slowest build by the clock, after runs that the harness calls void are dropped.
- **Limit 1, from the pace:** the costliest named square within P ticks: 67 ms for 2, 100 for 3.
- **Limit 2, for squares nobody found:** the bound's own counts, each times what one land, one step, one shaped node and one test against a link near by took in that run, within K ticks: 200 ms for 6, 300 for 9. Then even a square at the bound is there in time if its worker was free.
- **The pace is the smallest P of 2, 3, 4, 5 and 10 that holds both.** If that is over 3, the slice's joining has to change.
- **It is disproved** by one build over limit 1 that is not void, or by a square whose counts pass the bound.
- The remembered noise corners come in only if P = 2 fails.
