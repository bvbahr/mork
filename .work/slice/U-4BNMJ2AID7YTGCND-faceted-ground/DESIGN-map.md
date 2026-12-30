# Design: the map's layout, for slice/faceted-ground's generator

How a world is laid out from its seed: countries, places, roads, tunnels, lone buildings, and what the generator has to hold to. It was designed in task/map-design (U-B3DYJFH5EUPAZBQV). Its last review said sound with findings, and the claims it found too wide are narrowed here. That task's SURVEY.md, in git's history once the task is closed, says where the methods come from.

Three limits below were tightened when it was built, and the figures reckoned from them with it: a square has 12 roads at most and not 25, and a road tries 300 m of tunnel and not 500, with two bores and not four (D-FYDN4WUOT3WVKDJ5).

"The sketch" is a throwaway program, described under "What the sketch showed". "The first draft" is the layout before the owner's answers, and "the round before" the one between that and this.

## What the owner answered
On 2026-12-23, on the sheet `map-design/map-design.ask.json`:

| Asked | Answer | What it became |
|---|---|---|
| How far apart places are | "a wider span, so e.g. between 450-1350 m" | No two places with something in them nearer than 450 m, and each district has a spacing of its own ("Places") |
| Buildings alone in the country | A few; what counts is what they are, "a simple little cattle shack in the middle of nowhere" | Kinds of lone building with a worth of their own ("Lone buildings") |
| How much is rough | About a third. "it'd be really cool if we could design for (road)tunnels too - and especially thinking about subterranean POIs" | The kinds stay as they were, with "Road tunnels" and "Places under the ground" |
| Land too steep for a road | "tunneling would be cool" | A road goes through where a cut would be too deep |
| What asphalt joins | Neighbouring towns | Asphalt between them, lesser roads elsewhere ("Roads") |
| Faces too steep to walk up | Keep them; "no special code needed for this" | The land is left as the shapes make it. Nothing makes such a spot, and nothing prevents one |

On 2026-12-24, with the map there to walk in the client, on the sheet `map-walk/map-walk.ask.json`:

| Asked | Answer | What it became |
|---|---|---|
| How far apart the places feel | About right | The span stays |
| Which spacing to build on | The wider one | Spacings of 450 to 1050 m, and a third more places drawn ("How far to the next"). Every figure below from before that is of the narrower one and is taken anew by task/map-squares |
| Deep cuts | Keep them | As they were |
| Short tunnels | Keep them, from 18 m | As they were |
| How dark a tunnel is | Daylight near the mouths, black deep inside | "Road tunnels" |
| Straight roads in flat country | Try gentle bends, on every kind of road | Not designed yet. Task/map-squares does it before the generator is built, since the rule that lays a road's way changes |
| May the game wait for a square that is unusually slow | No: "let's try first to keep the player experience good" | Even the worst square on paper has to fit the pace. Today's bound does not ("When a square is not ready") |

## In short
- Two slow noise fields say what the country is like at a place. Each **kind of country** has a home in them. The ground's numbers are blended by nearness to those homes, so there is no border to repair.
- Each square of 1024 m holds one **place**, on the best of four drawn spots. Many hold only a crossroads, more of them in some districts than in others.
- Places are joined by the relative neighbourhood graph. Every link is a **road**, unless the land is too steep for any.
- Each road finds the cheapest way inside a narrow corridor, then gets a height that keeps its kind's slope. The land yields to it, and where a cut would be too deep the road goes through in a **tunnel**.
- **Under the ground** each place owns a reserve and each tunnel a strip. Nothing is built there yet, and nothing laid out now has to move when it is.
- All of it is whole numbers from the seed and content.
- **The main open risk** is a square of roads that is not ready when the sim needs it. There is a rule for it that breaks no replay. It can still make a slow host wait. The slowest squares a search found take a third of the time their pace gives them on the reference machine. One at the bound of a square's work might take longer than it has. No such square is known, but the owner wants even that one to fit, so the bound has to come down (task/map-squares).

## Kinds of country

### The first set
The set is small because each kind must change how one moves. Two that drive alike would be one kind with two looks, and looks are milestone/own-art's.

Shares are the range over seeds 5 to 16, each 16.384 km a side, by the nearest kind. Leans are of the bare land over 8 m, median and 90th percentile. "Push" is how far noise moves a node, and it is what shakes a car. "Stopped" is over seeds 5 to 22, and is how many straight walks of 100 m meet a 2 m facet over 50°.

| Kind | Share | Lean | Push | Stopped | On foot | In a car |
|---|---|---|---|---|---|---|
| Farmland | 37–46 % | 3°, 8° | 0.3 voxel | 0 % | Fast, no cover | Off the road at 5 to 10 m/s |
| Wooded hills | 24–36 % | 9°, 19° | 0.45 | 0–1 % | Easy, short sight | Slow off the road |
| Gullies | 5–12 % | 13°, 26° | 0.75 | 10–21 % | Slow, many ways down | A trap off the road |
| Crags | 8–20 % | 14°, 26° | 0.9 | 15–21 % | Climbing | Road only |
| Mountains | 4–12 % | 22°, 39° | 0.9 | 32–47 % | Climbing, some faces too steep | Road only |

The two right-hand columns are our reading, not measured. "Stopped" is worked out on the shapes: no zombie has walked them.

**Roughness.** The car was measured on the trial's fields, not on these kinds, and at other leans. Farmland has the push of the trial's calm field: 0.24, 0.48 and 1.09 g at 5, 10 and 15 m/s. Crags and mountains have the push of today's: 1.05, 1.86 and 2.43 g. The hills lie near the trial's half field: 0.54, 1.28 and 2.03 g. The comfort limit was 0.30 g. If the kinds ride like those fields, only farmland is within it, and only at 5 m/s. That is meant: it is what makes a road worth taking.

**Size.** Along straight lines a kind runs on for about 1 km at the median (0.9 to 1.5 by kind), and one stretch in ten passes 1.8 to 3.9 km. One sees 184 m at most, so a much smaller kind would read as noise.

### How a place's kind is found
Two fields, "how rugged" and "how broken up", are each the sum of two noises, with cells of 2 km and 1 km. Every kind names its home as a point in them. The weight of a kind is `blend − (its distance − the nearest distance)`, and nothing below zero.

- The ground is the same four noises everywhere, with their strengths blended by those weights. So more kinds cost no more noise.
- Kinds meet only if their homes are neighbours: farmland, hills, mountains. Content decides that by where it puts the homes.
- Within 512 m of the start the fields are those of the country that content names for it, and the pull fades out at 3 km. This keeps D-EMEOATUI2UBTABFN's promise at the start of every world. Beyond 3 km the pull is not worked out at all, since the square of the distance overflows far out.

**Recommended over:**
- *Voronoi cells*: any kind would meet any other, and a smooth border needs a search over neighbours.
- *A height function per kind, blurred*: the cost grows with the border's width.
- *Rings*: they need a centre.

### Passing from one kind to the next
There is no step, because every number of the ground is a continuous function of the two fields. A passage, the stretch where kinds mix, is 670 m wide at the median, and one in ten is under 300 m. Content sets no least width. Close to where the nearest kind changes, 0.03 to 0.47 % of the facets are over 50°, so a passage is no wall.

## Places
One a square, 160 m clear of the square's edge. The spot is the best of four: level, and in country where people settle.

Each place has only a size: empty (a crossroads), farm, village or town. One square in every four by four holds the town. The others draw their size from the odds of their kind of country. What is built there, and what one finds, belongs to other units.

A place evens its ground out to 8, 24, 56 or 128 m by size, and eases out beyond. It is not flat: 0.75 m of the land's shape either way is left, and a quarter of its bumps. Its cut has no limit. Towns are cut or filled by about 5 m at the median, and the worst place on seeds 5 to 22 by 44 m, a town in seed 16.

### How far to the next
Measured from each place with something in it to the nearest other, as the crow flies.

- **A slow field gives each spot its spacing,** between 450 and 1050 m, in cells of 4 km. Its middle part is stretched, so that both ends are common.
- **Two places need the greater of their two spacings between them.** Where they have less, the lesser is a crossroads, whatever becomes of the other. So no pair is left, and only the eight squares around one are asked.
- **Which is the lesser** goes by the rank that content gives its size, then by a drawn number, then by the square's own two numbers. All ranks are taken as drawn, before any place is taken away, and a region's town already counts as one. Otherwise the answer would depend on where one starts.
- **A region's town** is the place in its most settled country, among the nine squares left when the region's first row and column are set aside. Equal ones go by whether something was drawn there, then by the square's numbers. So towns are at least 1344 m apart, which no spacing reaches, and none is ever taken away.
- **A place is more likely than in the first draft,** by half, since this rule takes many away.

The spacing sets the least and the odds do the rest, so the span's upper end is a tendency and its lower end is a rule. The rule is what we ask to have decided. Its numbers are a first calibration.

**Chosen on foot, 2026-12-24: spacings up to 1050 m,** more districts at the ends of the range, and odds of a place a third higher; the sketch's options `new,settle=512,spread=1200,stretch=16`, in voxels. They are content, and stay under the 1344 m that the proofs allow. On the tuning seeds they gave 27.4, 36.6 and 26.7 % in the thirds of the span, 90.8 % inside it, and a middle eight in ten that is 726 m wide, from 604 to 1330 m. The price is some 9 % of places whose next one is farther than 1350 m, 16 % on the worst seed. They were tried on no fresh seeds yet.

**What spacings up to 950 m gave,** the ones first chosen. On seeds 5 to 22, 32.768 km a side:

| | First draft | Up to 950 m |
|---|---|---|
| Inside 450 to 1350 m | 93.0 % | 93.6 % |
| Nearer than 450 m | 3.5 %, the nearest 341 m | none |
| Farther than 1350 m | 3.5 % | 6.4 % |
| 450–750, 750–1050, 1050–1350 m | 38.8, 41.1, 13.2 % | 23.5, 46.8, 23.4 % |
| Eight in ten | 530 to 1142 m | 633 to 1257 m |
| Median | 799 m | 935 m |

So the short ways no longer outweigh the long ones, and places lie about 130 m farther apart. But **the spread itself was hardly wider**: the middle eight in ten covered 612 m, and then 624, where an even spread over the whole span would cover 720. That is what the wider spacings mend.

**Tried once and left out:** odds of a place that follow the spacing, more where places may lie close. The target was 27 % in each third and 90 % inside. It fills the near third only by emptying the far one: 26.5 and 20.5 %, 29.0 and 17.6, or 33.0 and 13.2, as the tilt grows. Where few places stand, the next is soon over 1350 m off.

**Weighed against it:** more play inside a square moves places nearer to the edge, and the margin there keeps the graph's reach at two squares. A second place in some squares gives short ways and doubles the graph's bound.

**Why a grid with a drawn spot:** the bound on the road graph follows from it. A free scatter of points would look slightly better and has no such bound.

### Lone buildings
They break the monotony and are worth little. So they are not small places: they have kinds of their own.

- **Which.** To start with a shed, a cattle shack, a hay store and a hut, each with its sides, height, blocks and odds by country. Shacks and hay stores belong to farmland, huts to hills and rougher country.
- **How many.** Content gives a number on a square kilometre. The sketch asks for one on 8 of 100 plots of 64 m, and some find no spot.
- **Where.** The first of up to four drawn spots in the plot that is off roads, places and tunnel mouths, and level enough. The floor is at the height of the ground before the door. No corner lies more than 1 m under the ground or 1.5 m above it, which the foundation fills.
- **Worth.** Each kind names a loot table on the server's side only, since what is in it must not be known to a client (D-FM5HROUS7T3JWQNK).

**What there is today.** Content has one block of numbers for all buildings (`worldgen.roles` and `worldgen.shape`): their materials, storey, foundation, door and roof. How often one stands, its footprint and its storeys are in code. There is **no loot at all**: items are listed, nothing places them, and only the seed for it is reserved. So to be added are the kinds, a density, and a name for the loot table. The tables themselves are milestone/survival-loop's.

## Roads

### What each kind joins and what it can climb
| Kind | Joins | Tread | Steepest | Meant for | Deepest cut or fill |
|---|---|---|---|---|---|
| Asphalt | Towns to each other, through what lies between | 7 m | 9 % | 20 m/s | 16 m |
| Gravel | Villages to their neighbours | 5 m | 14 % | 15 m/s | 16 m |
| Dirt | The rest | 4 m | 22 % | 10 m/s | 16 m |

- **Width.** With nodes 2 m apart, 4 m is the narrowest that still has a level tread. The level part reaches 3 m past the tread, so that no facet of the tread has a node off it.
- **Slope.** The limit is for the road's middle, by each stage's real length. The inner edge of a bend is shorter, so facets there come out steeper, by up to 1 % of slope. 9 % is near what road guides allow at low speed. The figures for gravel and dirt are chosen by us. The trial's car keeps nine tenths of each road's speed up to twice its limit or nearly so: 18, 26 and 43 % (*measured* on smooth slopes, task/car-on-roads).
- **Bends.** Between places the radius is 116 m at least, which is 0.35 g sideways at 20 m/s. That is proven for the road's line, whatever content asks for bending, and not for its facets. The tightest sampled was 119 m. Inside a place roads meet at angles.
- **Speed.** At grip 0.8 the trial's car kept to the tread on every road it drove at the speeds above. They are targets that were tried, and not the most a road bears: "Driven by a car", below.
- **Cuts.** They are tested eight times a stage, under the road's middle and both edges of the widest tread. Between those points the final ground passes the limit here and there, by 1.2 m at most. Places' own ground is left out, since there the place yields.

### How they find their way
1. **Which places are joined.** Two places are joined when no third is nearer to both than they are to each other. Of links equally long, one counts as the longer by a fixed order (task/map-squares, DESIGN.md, rule 3), so no triangle is left. Both ends work this out alike from places at most two squares away.
2. **Which links are main roads.** Each region of four by four squares joins its town to the towns east and south of it, by the cheapest way over the links inside a fixed window. If the window holds no way, that pair gets no main road, and its links keep the kinds they have without one.
3. **The way of one link.** The straight line is cut into stages of about 32 m. At each stage the road may stand on one of 33 lanes, 8 m apart. A search takes the cheapest way from end to end, where steep and bending both cost. A spline smooths it.
4. **The height.** It is the middle of the lowest line above the land and the highest below it that keep the slope. It is level until it has left each place's ground.
5. **Too steep.** If the cut is over its limit, the road tries a tunnel. If that will not do, or the two places lie too far apart in height, it becomes the next kind down and tries again. If dirt cannot hold it either, there is no road.

**A main road is a wish, not a promise.** It is chosen before anyone knows which links are too steep. Choosing it after that brought 86 of 96 through on asphalt for 69 in the first draft, but a cold square then costs about twenty times as much.

**Two far chunks agree** because a road belongs to its two places and to nothing else. No chunk, order or neighbour enters into it.

**Recommended over:** a search on the open land (its region has no small bound, and Galin's costs over a second), and exits drawn on region borders (roads that lead nowhere). What the corridor loses is the hairpin, so a mountain is gone round or not crossed.

### What yields where they meet
In this order, each over all that follow:
1. **The level part of a road.** Roads that share a place have its height there and leave it level. Where two still lie over each other after that, at different heights, the ground takes the mean of both, each weighed by how far inside its own edge the spot lies, so that neither edge leaves a step. No road ranks over another here. In the game's own content that is rare and small: 19 of 403 208 such nodes, a quarter voxel at most. How steep the blend is there is measured. It is proven for no content, and two roads can be built that make it steep.
2. **Banks and places' ground.** Each gives a lowest and a highest height. The land is held between the highest floor and the lowest roof. Where those leave no height, the ground lies between the two, nearer to the one whose level part is nearer. So two banks meet in a slope and not in a step.
3. **The land,** then bumps and push. These fade to nothing on a road. They come back over the length its bank may have, or bank and push together would be too steep to walk.

A place's ground yields to a road, and never the other way: a tread is even right through a town.

A road's bank rises at 2 in 3 for as much height as the road may be cut, and steepens only past that, without bound, so that it has met any land before 127 voxels, 63.5 m, from the road's middle. From there on a road does nothing, neither to the ground's height nor to its depth. A bank within the limits is itself under 50°. A place's bank starts at 1 in 4 and steepens as it goes. Past 176 m from its level ground it does so without bound, so that it has met any land before 256 m, where the place does nothing any more.

Over a tunnel the land keeps its own height. Only close behind a mouth does it still give way to the cut before it, as far as the tunnel's cover allows.

## Road tunnels
A road goes through where its cut would be deeper than 16 m. The rules, and why each is so:

- **All three kinds may.** Each tries it before it becomes the next kind down. With asphalt alone two more of 96 main roads broke off in the round before, and a dirt track through a hill is a thing to find.
- **250 m at the longest,** along the road's own curve. In the round before, 500 and 1000 m joined no more main roads and only kept a few more on asphalt. At 20 m/s it is 13 s of dark, on foot 50 s.
- **Room.** 6 m high over the road, and 3.5 m past the tread on each side: 14 m wide for asphalt. A lorry's 4.5 m stays clear at the walls too. Narrower, the lattice's slanted walls would reach the tread.
- **Cover.** A whole layer of rock cells, 2 m thick, lies round the room from 7 m behind each mouth on, in the final field and not in the land before roads. That is proven at the nodes (task/map-squares, DESIGN.md, "Tunnels"). Beside it the ground at every node over the bore has to lie 4 m over the room. At the room's outline there is a thin film of air, seen up to 0.4 m thick, with some 3.9 m of rock behind it. Nothing rests on it.
- **18 m at the least.** That is the shortest with a middle that has its cover: 7 m behind each mouth, and two cells between, so that a whole cell of the room has its layer of rock whichever way the road runs. Anything shorter is no tunnel, and the road does without.
- **Grade and bends are the road's own.** A tunnel is a stretch of its road, with the same line and heights. A straight bore would need a second search, and nothing asked for it.
- **Mouths** keep off a place's reserve, for what may lie under it. At a crossroads with nothing in it 16 m will do.
- **Daylight fades from the mouths inward,** the owner's choice: a short tunnel's floor is seen throughout, and deep inside a long one it is black and takes a light. Columns alone say only that there is rock above, so the light needs a way to come in from the side (task/air-and-sun and the generator).
- **Before a mouth the cut may be 24 m deep,** for 64 m along the road at most. This is digging deeper, which was not meant to be mixed in, and it is needed: on a slope one side of the road is over 16 m deep before the other has the land a mouth needs. Without it 7 of 96 and 58 of 480 break off, close to the 8 and 60 of no tunnels at all.

**How one is attempted.** A road tries it when its kind's cut fails, before it becomes the next kind down.
1. Its heights are drawn again, lower: raised over the land by 12 m at most, and otherwise as deep as they must.
2. Every 4 m along it the land is known. A test is *deep* where the land over the tread and both walls lies 12 m or more over the road, its room, its cover and 2 m for bumps, and where the next rule lets a tunnel be. It *must* be bored where the cut would pass 16 m, or 24 m before a mouth.
3. Each run of deep tests that holds one that must gives one bore, and a road has four at most. The bore first reaches as far to both sides as the run and the 250 m allow, since a mouth is best where the cut before it is shallow. If its cover fails, it is tried once more as short as it may be. A link may try 500 m in all, over its kinds and both tries of each bore. A bore grows no farther than what is left of that, and each try is taken off before its test.
4. The cover is tested on the ground as it will be, at every node over the bore and within 4 m and one facet of it. It has to lie 10 m over the road, and high enough for the whole layer of rock under "Cover". What counts there is this road and the nine places round the node. If one node is too low, or a test that must lies in no bore, this kind has no tunnel here.

**A tunnel is alone in its rock.** Its footprint is 15 m to each side of its middle: half the widest tread, the side room, the cover and two cells for the lattice. It may lie only where no other link's corridor and the 64 m of its banks reach, and no place's reserve.
- *All of that follows from the places,* before any road is searched. So every chunk gives the same answer, and nobody has to know a neighbour's finished road.
- *It holds both ways.* The other road's tunnels keep off this one's corridor by the same rule.
- *Every link near by is checked,* those that share a place with this one included, as the sketch does. No proof stands in for that. Two links leave a place at more than 60°, those of equal length too, since one of them counts as the longer. In the sketch no two corridors overlapped, and no two links came closer than 60.2°.
- *How far apart.* The middle of a tunnel needs 79 m to another corridor. The sketch asks for 82 at its test points, 4 m apart, and between them 81.9 m was the least seen. That 3 m are enough between the points and for the rounding is proven, if the generator works its test points out in 256ths of a voxel. The sketch rounds them to whole voxels.
- *It costs four main roads of 576:* 6 and 53 break off, for 6 and 49 without it.

**How many main roads break off:**

| | Seeds 5, 9, 14 | 15 others tuned on | 6 fresh |
|---|---|---|---|
| First draft, its own build | 13 of 96 | 48 of 478 | – |
| Wider span, no tunnels | 8 of 96 | 60 of 480 | 14 of 192 |
| Wider span, tunnels as above | **6 of 96** | **53 of 480** | **13 of 192** |

**So tunnels join few main roads:** 10 of the 82 that would break off on these 24 seeds, and one of 14 on the fresh ones. About one in eleven still breaks off. What tunnels do more often is keep a road's kind: 623 main roads are asphalt all along, for 600 without them.

**How many there are:** 114 on the 18 tuning seeds, each 16.384 km a side, so 1 to 10 on such a map, on 99 of 6768 roads. They are 12 to 232 m long, half of them under some 72 m and one in six under 30 m. The fresh seeds have 33, of 12 to 199 m. That was the sketch with 12 m at the least. By the rules above there are 99 on the tuning seeds, of 20 to 232 m, half of them under some 78 m and 13 under 30 m. On 48 seeds 154 main roads of 1536 then break off, for 150.

**Most roads that still break off want a bridge.** Of 80 links that fail on the tuning seeds, 45 do so because the land falls away under them by more than 16 m, 18 because no mouth comes near enough to a deep cut, and 12 because another road or a place is too near. If a road might also stand 32 m over the land, 5 of 96 and 30 of 480 would break off. Bridges are named for the backlog. A cut of 24 m everywhere and no tunnels would do better than tunnels, at 6 and 29, and leaves wide scars.

### In the depth field
A tunnel is cut from the field itself. Depths are in 256ths of a voxel, above zero in rock. Lengths below are in voxels of half a metre, and stand for that many times 256:

```
depth(x, y, z) = min( ground(x, z) − y,  bore 1,  bore 2, … )
bore           = max( h − y,  4 · (a − w − 7),  y − h − 12 )
```

Here h is the road's height at the point of its line nearest to the node, a the distance to that point from above, and w half the tread. The three are the floor, the walls and the crown. The greatest of them holds, so a node is in the bore only if it is inside all three.

- **Where along the road.** A bore takes part only at nodes whose nearest point on the line lies between its two mouths and less than 127 voxels away, since a road does nothing beyond that. Elsewhere the ground alone is the depth. At a mouth the floor and the ground outside are one height by one formula, so no step comes between them.
- **Several bores** each give their value, and the least holds, as between a bore and the ground. By the rule below no two are near enough to matter.
- **Why four times for the walls.** Inside a cell the field is a straight line between nodes. The floor under a tread is made by nodes up to 5.66 voxels beyond it, and by those a cell above the floor. There the wall's value must be the lesser of the two, or the floor is lifted at its edge: 4 × (7 − 5.66) = 5.4 voxels is more than a cell of 4 and what the road climbs across it. At twice, as first drafted, it was not, and that was why two points of the floor failed in the round before.
- **It comes out clean at 2 m.** The floor is as smooth as the road outside. That is because the bore is much wider than the cells: today's caves break up at this grain, and this does not.
- **Walls and roof are bare rock in facets of 2 m,** with a kink where the bore turns against the lattice. The floor is the road's surface.
- **No lining of voxels in the first version.** Placed blocks would step by 0.5 m along a slope, so a floor of them could not be driven. Walls or a portal of blocks can be put in later, as buildings are, and there is 3.5 m of room for them.
- **It is one function,** and every reader of the ground has to ask it with a height: bodies, the horde's far reads, the client and the light.

## Places under the ground
None is designed here. This is what the layout leaves open, so that a mine, a cellar, a bunker or a side chamber can come later and move nothing.

- **Who owns them.** The place above owns what lies under it. A road tunnel owns what opens off it. Nothing under the ground is without an owner, so nothing new has to be searched for.
- **How far out.** A place's reserve reaches 64 m past its level ground, and 160 m at most: 88 m for a farm, 120 for a village, 160 for a town. A place is 160 m off its square's edge, so a reserve never leaves its square, and two never meet.
- **A tunnel's strip** is 32 m to each side of its road. It is kept free for later, and is no promise that all of it can be dug out: from some 18 m off, another road's bank may already shape the land above it.
- **How far down.** The world goes to 512 m below zero (D-BRJGP6EVDI7UABQI), and the lowest land lies at about −25 m. So there are some 480 m under any place. The generator makes any chunk in that range.
- **What keeps them apart.** Tunnels keep off every reserve. No road comes within 160 m of a place that is not its own, in anything sampled. Caves keep off reserves and strips. A mine that should reach another place's would need a rule of its own.
- **Nothing laid out moves** when one is added: no road, place or building. Whether a saved world gets new hollows is a question of its own, for whoever builds the first.

**What they would need:**
- *Ground*: the same function as the tunnel, with more shapes. Two cells of rock between any two hollows.
- *Light*: a column's highest opaque voxel already darkens what is under it (D-DN5S2O3ILYK6OQWP). It goes by what stops light and not by what bears a body, which content sets apart. Lamps are blocks. Grass that glows in caves is a known fault of the look.
- *The horde*: zombies walk straight at what they notice and know no way round (D-4CAVBY52XNUR55NB). They will crowd over a mine and not come in. Who should live there needs another way of moving.
- *Hanging ground*: rock over a hollow must not count as cut off because it was made that way.

**The least that has to be in the first version:**
1. Every reader asks the ground with a height, and may find air under rock.
2. Caves keep off reserves and strips.
3. Whose the ground under a place or beside a tunnel is stands fixed, though nothing uses it.

**What can wait:** how a square lists other hollows, where their numbers are drawn from, every shape, ways in from a building or a tunnel, what is found there, who lives there, lamps and lining.

## When a square is not ready
A square's roads take milliseconds to find, 24 for the slowest known. The sim, the client's prediction and the horde's far reads all need them.

**The rule is the chunks' own** (D-EPAZAW7B2F6GAWUE). A square handed to a worker at tick T is there from tick T+K, never sooner and never later. One is handed out every P ticks. **P is 2 and K is 6,** as measured (task/map-squares, DESIGN.md, "The pace"). A square asked for may first wait its turn. If a worker is late, the sim waits, and it counts an overrun. The world never differs, so a replay holds on any host.

- **Which squares a body reads.** A chunk lies whole in one square, since 1024 m is 128 chunks. So a body near others, which reads chunks it holds, needs no square beyond theirs. A far mob reads single points, and one turn of it clears its way for up to 15 ticks (`WAY_TICKS`), each piece from where the last one ended. So the farthest it reads does not follow from one tick's step. It is a rule here: a way ends before it would read farther than 16 m from where the mob stands on that turn. Today's zombie walks 1.5 m in those ticks at 30 Hz. Only a mob faster than some 25 m/s would have its way cut short.
- **Who asks** follows from the sim's state alone, and for more than is read, so that the square is there first:

  | | Asks within | Lets go beyond | Side of its box | Squares at most |
  |---|---|---|---|---|
  | Player | 368 m: 184 of view or of the sim's reach, whichever is farther, and 184 of margin | 400 m | 800 m | 4 |
  | Mob | 48 m: 16 of reads, 32 of margin | 64 m | 128 m | 4 |

  A box no wider than a square touches two of them along each axis at most, so four. A body that stands or falls on a corner has asked for all four.

  The 184 m are the farthest view the base game offers (`view_distance`), since the server makes every chunk a client asks for, if only to tell its hash. So a player's distances follow from content. The sim's reach counts as the residency rounds it, up to whole chunks. A content whose reach is farther than its view would else hold chunks in a square that nobody asks for. With the same margin and gap a view or a reach of up to some 290 m keeps the box within a square, and a farther one is refused or takes more slots.
- **In what order.** Who is next is settled at the moment a square is handed out. First come the squares that a player wants now, the one a player has wanted longest without a break in front. Then come those that only mobs want, by age. Equal ones go by the square's numbers. So a square changes class with its askers: a player who joins where a mob has waited for minutes does not wait with it.
- **Three states,** and each change follows from the tick and the asks alone:
  1. *Waiting*: asked for, with its slot. If nobody wants it any more, it is forgotten.
  2. *Building*: handed out at tick D. It cannot be called back. If all let go it is finished all the same, and dropped at D+K. If someone asks for it again meanwhile, it is simply kept, and not sent twice.
  3. *There*, from D+K, until nobody wants it. Asked for after that, it waits anew.
- **The slot is held through all three.** So the table needs four for each body, and one for each square still building that nobody wants: 4 × (players + mobs) + K/P. With 8 players and 256 mobs that is 1059.
- **A square's list is written into its slot,** which has room for the fullest square from the start (`core/src/world/ground.rs#SquareSlots`). A slot given up may still be read by a chunk job. Then the thread that is to write the next square there waits for that reader. On the reference machine no such wait was seen with eight players and 256 bodies.
- **The gap between asking and letting go,** 32 m and 16 m, keeps a body that turns back and forth at a border from asking anew each time.
- **Until it is there:**
  - The sim takes up no chunk in it, so the ground there is solid, as it is today.
  - A client's want of a chunk in it waits, if the square is one its own player asks for. A want in any other square is refused at once, at most 64 a tick for each player, so no client can have squares made where it isn't.
  - A mob in it stands, notices nothing, and if falling hangs and keeps its speed. A far hunter whose read would cross into it stands at the edge.
  - Someone who joins, respawns or is moved is not placed yet.
  - An edit waits with its chunk.
- **The client** makes its own squares, and its chunks wait for them. Its prediction already has a case for ground it does not hold. The server alone decides, so a slow client sees land late and changes nothing. In detail (`core/src/replica/squares.rs`, `core/src/session/squares.rs`):
  - *Four slots,* laid with the session on new ground. The volume it holds touches two squares a side at most, and no two of those four agree in whether each of their numbers is odd, so that names the slot.
  - *What is wanted follows the view.* One square is made at a time, the nearest first, by the threads that make its chunks. A slot is written anew only once no job reads it, and the frame never waits for one.
  - *What waits is found by what it is still owed.* A chunk, a column or a mesh whose square isn't there is left as it is. When the square is there, one pass lists all that wait for it. So no wait hangs on an event that could be missed.
  - *What it costs* (reference machine, 2026-12-28, without the looks lead's light by the lamp): the longest frame in which a square was made is 7.7 ms, in which the chunks behind were let go 5.4 ms, and the pass that wakes the waiting takes 0.17 ms at most.
- **Never** bare land instead, a skipped move, or an answer when a worker happens to be done. Each would let the worker's speed into the world.

**How long a player waits** has two parts, and only the first is proven.

*For squares,* whatever mobs ask for: before a square come only those that a player has wanted longer, and p players want 4p at most. So it is there within 4pP + K ticks, 14 for one player and 70 for eight.

*Until one stands on chunks:* 23 ticks for one player, 0.8 s, and 110 for eight, 3.7 s. This holds **only if joiners get all six chunks that are sent a tick**, for their 27 each. The server sends chunks for players who move out of the same six, so the generator has to see to it.

**Today's join outlives these waits, by the pace.** The server allows a request for a seat 5 s, the sim's answer included (`join_patience_ms`), and the sim works out where the player stands before it answers. At 30 Hz that is 150 ticks at most, since the 5 s are clock time and begin before the join has a gate. They are fewer when ticks are skipped or all gates are taken. So eight who join at once and far apart have 40 to spare. At P = 3 they would have 5, and at 4 they would not fit. A longer patience, or another rule for joining, is the owner's to say.

**A player who moves** needs squares for two things. The sim holds chunks for 16 m around them (`sim_reach`), so what they stand on has 352 m of head start: 528 ticks at 20 m/s, far more than the 70 that eight who join can take. What they see has the margin alone: 184 m, or 276 ticks, and that is enough as well.

**Mobs have no bound while players keep asking.** Eight who drive at 20 m/s in eight directions take 2 % of the pace, and mobs get the rest: the last of 256, each alone on a corner, then has ground after 70 s, and after 68 s with no player at all. Eight players who come, stand and go on to far places without end take the whole pace, and no mob gets anything. That takes players who are moved over and over, so we accept it. After a restart the server builds what the saved mobs ask for before its first tick. In play a mob that outruns its squares stands until they are there. Hunters mostly come in crowds, and a crowd shares its squares.

A model of the queue, with no engine in it, bears this out in nine scenes: eight who join beside 256 waiting mobs, one who joins on the last mob's squares, players who ask and let go and ask again, others who never stop arriving, and so on. It runs the same whatever the builder's speed. It ran at the pace first planned, P = 10 and K = 30, by which a square is there within 350 ticks for eight and one stands after 390. The longest a square took a player was 345. A joiner stood after 348, but in the model only joiners are sent chunks. The table was never over 1059.

**What stays open, and it is the main risk.** This does not promise that a tick never waits. It promises that one waits only for a square, or on a host, too slow for the pace. The pace allows a square 67 ms, and 200 until it is there. On the reference machine the slowest found takes 24, beside a thread that makes chunks and with nothing else running. The server's own load and the players' machines are not in that. A square at the bound of its work might take 185 to 297 ms, worked out and not measured, so the sim might wait 97 ms for one. No such square is known.

**The owner does not accept that wait,** however unlikely. So the bound itself has to fit the pace, 67 ms a square and 200 until it is there, by less work or by tighter limits on roads and tunnels, before the generator is built (task/map-squares). "What the generator has to do" lists what else must hold first.

**Storage is of three kinds,** each sized at load:
- *Finished squares*: 1059, by the count above, and one for each square round the spawn, which the server keeps for good; four in a client's session.
- *Waiting ones*: the same slots, each held from the ask on.
- *A maker's scratch*, two on the server and one in a session: the places, links and ways of one build. A build starts from nothing and keeps nothing. The sketch's saving between neighbouring squares is left out, because what it saves depends on the order.

## The bound
The counts come from the sketch. Times are medians on the build host, which is always loaded, alternated with today's generator. They compare the two and judge no budget.

| | Work | Today |
|---|---|---|
| Ground of a chunk column | 25 nodes, 200 noises, 11.7–12.6 µs | 256 columns, 1024 noises, 10.1–11.0 µs |
| Whole chunk at the surface | not known until the generator exists | 67–72 µs |
| A square, nothing known | 89 000 noises on average of 60, 169 000 at most of 2160; 4.5–4.9 ms in the quieter runs | none |

The first draft's rules, run in turns with these on the same 60 squares, take 84 000 noises on average. So the span and the tunnels cost a square some 6 % more. The host was too busy this time for the times of whole squares to say more than that. A tunnel's part in a chunk is not timed.

- **A chunk's own ground costs about an eighth more than today's.** It is a fifth of the noise, but it also blends kinds and measures the distance to each road at every node.
- **No link is longer than 1882 m,** by a branch and bound over where its two ends may lie. Hence at most 59 stages, and under 22 000 steps for a search.
- **Two squares each way hold every link of a place,** so its search asks 24 squares and not 48. A place three squares off along an axis is at least 2368 m away, and no link is that long. What rules a link out is no farther from either end than the link is long, so it lies within two squares too. Only 16 of the 24 can hold a partner: those one square off, one and one, or two and one. The sketch still asks 48.
- **At most 25 roads can shape a square.** An octagon round each link holds all that its road may shape, and a square lists the links whose octagon it touches. 44 pairs of squares can hold one. At most 5 of those links start in the square itself, 12 lie between its eight neighbours, and 8 start two squares off along an axis. The most seen is 8, in 13.5 million squares.
- **The wider span leaves these as they were.** A place is still in its own square, 160 m off the edge. Whether it is a crossroads takes its eight neighbours, since the spacing is never over 1050 m and a place two squares off is at least 1344 m away.
- **The work of the worst square is bounded:** 251 000 lands at most. A land is one reading of the ground before places and roads, with seven noises. 115 000 of them are for the cover of tunnels, and every other kind of work has a cap of its own. The costliest square found takes 32 802. The sums, proofs and times are in DESIGN.md of task/map-squares.
- **Memory.** A finished list is 19 800 bytes at most: 25 roads of 608, with up to four tunnels in each, nine places of 56 and 256 lone buildings of 16, by the sketch's records. A table of 1059 squares is then 21 MB, without its own data. A worker's scratch is 61 494 bytes. So squares need no store of roads that they share.

These hold for the numbers the generator keeps, and for content inside the ranges below.

## What content says
It keeps the shape of today's `worldgen` entry: whole numbers, keyed maps, roles for blocks, and all of it part of the structural identity. Keys are only names. **Nothing follows from their order:** whatever needs a certain one names it.

- `countries`, keyed: `home` (two numbers), `base`, `octaves` (four), `push`, `settled` (how readily a place settles here), `sizes` (odds by place, by name).
- `start`: `country`, by name, with `calm` and `fade`. Without it the start is like anywhere else.
- `roads`, keyed: `half_width`, `rise`, `cut`, `tunnel` (the longest it may have, from 18 to 250 m, and nought for none), its surface's role, and `else`: the road it becomes where the land is too steep. Without `else` there is no road then. Along `else` a road is better than the next.
- `way`: what a road pays for steepness, for leaving the straight line, for turning, and for arriving at its far place off the straight line or off the bend that main roads share there, against its length; and what a main road pays for wild country and for height between two places. One set for all kinds, since a road's way is sought before its kind is known.
- `places`, keyed: `level_radius`, `rank` (which of two stays where both are too near), and `asks`: the road it wants to its neighbours. Where two differ, the better road is built.
- `spacing`: the least distance between places, how much more it may be, and how sharply districts differ.
- `lone`, keyed, at most 16 of them: `sides` (none over 48 m), `storeys`, roles, `odds` by country, by name, and `worth`: the loot table, which the server keeps to itself. Beside them `lone_density`, on a square kilometre. Without `lone` nothing stands alone.
- `centre`, may be left out: which place a region has once, and `joined_by`: the road between centres. Without it there are no towns that must be, and no main roads.
- `blend`.

**A game without places** leaves out `places`. Then there is no levelled ground, no road and no square to wait for, and none of the storage. With one country as well, it is an open world of one kind. Places without roads are places that ask for none.

**Refused at load,** since each would break a proof or the arithmetic:
- a name that is not there; roads without places; an `else` that leads back to itself; roads whose order `else` does not settle
- no country, more than the generator has room for, or two with the same home
- `blend` under 1, or `fade` not beyond `calm` or past the bound in which the pull is worked out
- heights, `octaves` and `push` with which the ground could leave the world's heights or the numbers' room, taken over all countries at once, since a place may stand at one country's height under another's push
- a road under 4 m wide, or over 7 m, with no `rise`, with a `cut` over 27 m, since its bank needs room to steepen within the 64 m kept for it, or with a `tunnel` over 250 m, or under 18 m and not nought
- a cost in `way` under nought, or so high that a whole way's sum leaves the numbers' room
- a `level_radius` over the 160 m that a place keeps from its square's edge
- a `spacing` that can pass 1344 m, since more than the eight squares around would have to be asked
- a lone building with a side over 48 m, more than 16 kinds of them, or a `lone_density` that needs more than one a plot

The exact limits are written with the generator, each beside the proof that needs it. The sketch checks none of this: it picks countries, roads and sizes by position.

**The generator keeps** the cells' sizes, the square, the region, the stage and the corridor, since the bounds on links and roads are proven for those. It keeps a tunnel's height, side room and cover too, since those are what comes out clean on a 2 m lattice. The costs of the search are not among them. No bound on links or roads rests on them, as the corridor holds a road whatever they are, and they decide how the world drives (D-QM2KRIGLVLWDQP7E).

**No game's word enters the core.** It knows countries, places and roads. "Farmland" and "asphalt" are keys in deadvox's content, and a terrarioid would name its own. The layout knows depth only as reserves under places and tunnels, so a terrarioid's layers underground need a design of their own.

**Steep faces** stay, as the owner chose. They stop a straight walk. They are no promise of safety: this ground comes in after zombies can bash (D-BBQJOQ6UQIO44Q34), and what sliding and digging do there is not tried.

## What the sketch showed
Each check had the result that would disprove it, and its bound, written down before its first run. **The rules were chosen on seeds 5 to 22. Seeds 29 to 34 were run once, after the rules and every bound were fixed.** All rows are from one build, and only the cover was measured again, on the same tunnels. Seeds 23 to 28 were the fresh ones of the round before and are not in the tables. Seed 27, where a tunnel's floor had failed, was run again as a case and passes.

Windows are 16.384 km a side, but the span's are 32.768 km and the lone buildings' 8.192 km.

"Every facet" means both triangles of each cell, wherever all three corners lie within a facet's diagonal of the tread. That covers each facet a tread touches, in tunnels and across mouths too, on the final field. Places, town pairs, tunnels and lone buildings are all counted. A tunnel is looked at every metre along it. The rows on order, borders and what is left out are samples.

**What the owner's answers brought:**

| Would disprove it | Bound | Seeds 5–22 | Fresh, 29–34 |
|---|---|---|---|
| Too few places with their next one 450 to 1350 m off | 90 %, and 85 % on each seed | 93.6 %, worst seed 89.7 | 94.1 %, worst 92.3 |
| A place with another nearer than 450 m | 0 | 0, nearest 451 m | 0, nearest 453 m |
| Bunched: a third of the span with too few places | 20 % in each | 23.5, 46.8, 23.4 % | 25.8, 46.2, 22.1 % |
| Main roads that break off | 1 in 16 | 6 of 96 on the seeds it was written for; **53 of 480 on the others: failed** | **13 of 192: failed** |
| Rock in the way of a load as wide as the tread and 4.5 m high, through each tunnel and 20 m out | 0 | 0 of 2.2 million points | 0 of 0.56 million |
| A tread's facet with a corner in a tunnel, or across a mouth: over 6 % across, over 1.06 times the limit and 0.5 % along, or not one flat piece in the field | 0 | 0 of 46 496, 2255 of them across a mouth | 0 of 12 017, 637 across |
| Under 4 m of unbroken rock over or beside a bore, from 4 m behind its mouths, measured from the room's outline itself | 0 | **42 065 of 188 790 rays: failed**, since they start in air, by 3 cm at most | **12 152 of 50 169: failed**, by 1.5 cm at most |
| The same rays, from the first rock they meet (told beside it, not a bound) | – | least 5.8 m | least 5.7 m |
| A tunnel under 12 m, or over 250 m along its road | 0 | 0: 12.2 to 232 m | 0: 12.2 to 199 m |
| A tunnel's footprint in another link's corridor or its banks, in a reserve, or in another's footprint | 0 | 0; from its middle 81.9 m to a corridor, 79 needed | 0; 82.3 m |
| A road with a tunnel that is other when asked for from nothing | 0 | 0 of 99 | 0 of 30 |
| A road within 160 m of a place not its own | 0 | 0, nearest 333 m | 0, nearest 351 m |
| Lone buildings on a square kilometre outside places | 15 to 20 | 16.9 to 19.3 | 17.8 to 19.1 |
| The ground before a lone door over 0.6 m off its floor | 0 | 0, worst 0.25 m | 0, worst 0.25 m |
| A lone building on a road, a place or by a mouth | 0 | 0 | 0 |

**What the first draft was asked too:**

| Would disprove it | Bound | Seeds 5–22 | Fresh, 29–34 |
|---|---|---|---|
| A sampled road or node differs by order or cold start | 0 | 0 | 0 |
| Debug and release differ, near or out to 2³⁰ voxels each way, in tunnels too | 0 | 0, seeds 5 and 6 | not run |
| Places not joined, before refusals | 0 | 0 | 0 |
| Places off the largest net, after refusals | 14 of 144 | at worst 5 | at worst 1 |
| Two links' corridors overlap away from a shared place | 0 | 0 | 0 |
| The longest link | 2443 m, since proven 1882 m | 1752 m | 1726 m |
| Every facet of every road: steeper along it than the limit itself | 0 | **0.8 %, by up to 0.96 % of slope: failed** | **0.7 %, by up to 0.94 %: failed** |
| The same facets: over 1.06 times the limit and 0.5 % | 0 | 0 of 29.0 million | 0 of 9.9 million |
| The same facets: over 6 % across | 0 | 0, worst 1.00 % | 0, worst 1.09 % |
| A tread's node off places' ground filled by over 18.7 m | 0 | 0, the highest 17.2 m | 0, 16.5 m |
| Such a node cut by over 18.7 m farther than 64 m along the road from a mouth, or by over 26.7 m at all | 0 | 0; 52 m off at most, the deepest 25.0 m | 0; 51 m, 23.9 m |
| A tread cut by a lesser road, or two level parts apart in height | 0 | 0 | 0 |
| A road or place left out that would shape a node | 0 | 0 | 0 |
| A node that differs between squares, on x and z borders and corners | 0 | 0 of 3000 each, each seed | 0 |
| Every facet of every road, town, village and farm: over 50° | 0 | 0 | 0 |
| More steep points within 24 m of roads than on the land with its places and no roads | no seed | none, 6756 for 48 332 | none, 1942 for 14 753 |
| A town shut on more than half of 16 straight ways in | 0 | 0 of 288 | 0 of 96 |
| A village shut in the same way | 0 | **1 of 710: failed** | 0 of 261 |
| Shake over 0.30 g at the road's speed, in a model, tunnels' floors too | 0.30 g | at worst 0.13 g | at worst 0.12 g |

**Main roads** were expected to fail on the fresh seeds, and we wrote that down before the run. The cause is under "Road tunnels": what is missing is a bridge.

**The cover failed as measured from the outline.** The field is nought there by its own formula, so rounding, a bend drawn straight across a cell, or a road's nearest point found in two steps leaves a thin film of air on the wrong side. Every ray that failed starts in such a film, and behind it none has under 4 m of rock. How thick it can get is seen and not bounded: up to 0.4 m in a wider search. Nothing rests on it now, since the cover is asked for as a whole layer of rock cells ("Road tunnels"). An earlier run began 0.2 m farther out and counted that as rock, so its figures are withdrawn. The very first one was changed too: it began at any rock, and 32 rays met a thin edge that juts into the room where wall and roof meet.

**The village that failed** lies in seed 19. Nothing keeps a village from being drawn beside steep ground. Farms have no bound: 16 of 1998 are shut in the same way.

**The slope limit that failed** is a fault of what we promised, and not of the roads: it holds along the middle. "Slope", above, says so.

**How towns are joined.** Of the 768 pairs on these 24 seeds, 623 have asphalt all the way, 73 turn to a lesser road somewhere, and 72 break off. With the search widened by 5 squares, one can drive between all 768 by some road. The way is 1.22 to 1.39 times the straight line, at the median of a seed.

**The first runs failed, and we changed the design.** The log beside the sketch has each run. With 8 m as the deepest cut, 160 of 384 pairs of towns broke off. With 16 m for asphalt alone, banks were too steep on one seed.

**Driven by a car** (*measured*, task/car-on-roads, branch trial/car-on-roads at 5c8fd5f15, `core/examples/look_roads`). The car spike's car and driver drove 51 roads from three seeds both ways, from the edge of one place's ground to the edge of the next. The bounds were set before the first drive, and the roads were chosen by rule: by lot, the steepest, the tightest bends, and all three with a tunnel.

| | Bound | Asphalt, 20 m/s | Gravel, 15 m/s | Dirt, 10 m/s |
|---|---|---|---|---|
| Roads | | 19 | 15 | 17 |
| Shake at the seat over a whole road, the worst | 0.30 g | 0.095 g | 0.067 g | 0.040 g |
| Widest place of a wheel from the middle, of half the tread | within it | 2.16 of 3.50 m | 1.38 of 2.50 m | 1.09 of 2.00 m |
| Longest a wheel is in the air | 0.3 s | 0 | 0 | 0 |
| The hull strikes ground, wall or roof | never | never | never | never |
| *Beside it, without a bound:* drives off the tread with grip 0.5 for 0.8 | | 1 of 38 | 0 of 30 | 0 of 34 |
| Drives off the tread one step faster: 25, 20 and 15 m/s | | 14 of 38 | 0 of 30 | 0 of 34 |

- The slopes, speeds, widths and the bends' 116 m stay as they are. This sample supports them, and it is no guarantee for every road.
- The road that fails with little grip does so one way only, holds at 19 m/s, and holds at 20 where its heights are flat or drawn out. The largest sideways push, on another road, also fell when the road was flattened: from 0.60 g over half a second to 0.40 g nearby on the same line. Whether the two have one cause, and which, was not taken apart (B-WTM47TFCAMOT3VZK).

**What the checks do not show:**
- *Terraces.* A map once showed fine steps near the start, from fractions too coarse in the slow fields. They have 16 bits now, but the figures from before are not kept, so the cure is not proven.
- *The ride.* The driver knows the road's middle and steers toward it by itself, as no player does. A car that comes through a place, where roads meet at angles, was not tried. Neither was the tightest bend a road may have together with its steepest slope or a crest: the tightest driven was 122 m, and 116 m only on flat ground. Where a wheel's edge is was worked out from the hub's place at rest and the tyre's width, and the error of that was not measured.
- *Other platforms.* None was tried. The argument is that there are only whole numbers.
- *Zombies.* A straight walk on paper is not a mob that slides along a slope.
- *A tunnel in the game.* No body, light or mesh of the engine has been in one. The pictures are the sketch's own. The trial's car went through three without touching them, two on asphalt and one on dirt.
- *The queue in the game.* The model has bodies, squares and one builder, and no engine.

**Where the sketch is:** branch proto/map-layout, commit 415e706fcc6c996cbf65c2d968b7a3990cbd7148, folder `map-layout-sketch`, never to be merged. It has both programs, the bounds with their log, and the outputs behind the tables here. Where this text leaves a rule open, its source says what was measured. Its README names what not to take from it.

## What the generator has to do
1. **One evaluator of the ground, in whole numbers,** gives a node's depth from its place, its height and the square's list of places, roads and tunnels. A height for each column is not enough, since a tunnel has land over it. Over it lies one lookup of marked voxels. Chunks held and the horde's single points go through the same two, or a mob far off would stand on other ground than one near by.
   - *What a far mob reads* has three bounds, and none gives another:
     - **One piece.** The box of a body and its way in a tick. At 30 Hz and the engine's 64 m/s that is at most five cells along each axis: 216 nodes in 36 columns, whose road and noise work a column's nodes share. The engine allows slower ticks, where a body may go farther in one. It only holds the way, the body and its step to 8 m together (`validate_against_tick`), so at most 294 nodes in 49 columns. A step on facets may read around that box as well, and what it declares is task/facet-body's to settle.
     - **One turn.** Up to 15 pieces, one after another. What a turn and a tick may read is a count the tier keeps, in voxels today, and needs a measure of its own on this ground (PLAN.md, point 5).
     - **The farthest read.** 16 m from where the turn began, by the rule in "When a square is not ready".
   - *What has to be measured there first, in this order:* on the reference machine, cold squares that take much work, beside normal chunk generation; then whole chunks with a tunnel in them; then 256 mobs far apart that clear whole turns, some of them near an edited tunnel, against what the tier may read in a tick.
2. **Squares follow the chunks' rule,** as in "When a square is not ready", with the three kinds of storage sized at load. Tests: eight joins at once and far apart through the server's own deadlines, one of them given up while it waits, dispersed hunters after a restart, a body that falls where four squares meet, one that turns back and forth at a border, and a replay with slow workers.
3. **Two workers make squares and nothing else, and at least one other makes chunks,** since a chunk has two ticks and a square may take many. One wasn't enough for the worst square (D-U34ZZSUJOSCJPX7D). A client's squares are made by its ordinary workers, one at a time.
4. **What yields to what is one function,** as in "What yields where they meet", and a test walks every facet of every tread, both triangles, where roads merge too.
5. **Caves and overhangs keep off** roads and places, a tunnel's strip, and a place's reserve at any depth. This is new: today a building only replaces the terrain where it has a block.
6. **Buildings stand at places, and a few alone,** by kinds that content names. Today they are on half of all plots.
7. **It says how a road's edge is drawn.** The surface's material is per voxel of half a metre, while the shape is per 2 m facet. In a tunnel the floor's voxels are road and the rest rock, so the material needs the road's list too.
8. **Slow fields keep 16 bits of fraction,** with a test that no node in gentle country lies far off the line between its neighbours.
9. **Positions out to the world's end are tested,** in debug and release: far out, the sketch's first form overflowed.
10. **Content is checked at load** against the ranges the proofs need.
11. **A body fits a tunnel.** The slice's first criterion names low tunnels. The body's trial gets one of these as well: 6 m high, on a slope, in a bend, and through both mouths.
12. **A tunnel is seen and lit.** Its inside is dark by the columns over it, and daylight has to fade in from the mouths. In a bend the far mouth may be out of sight.
13. **A square's list lives until the last chunk job that uses it has ended:** its slot isn't written before.
14. **Every tunnel's cover and floor are tested on the final field,** and a bore whose cover fails is refused by the generator itself.

**What must hold before the generator relies on the pace** of a square every 2 ticks, there after 6. The first four hold on task/map-squares, but for the bound's size in the first:
1. *A complete bound of a square's work* is written in its DESIGN.md, and its tests hold the generator to it. The slowest squares found fit the pace on the reference machine, and a square at the bound has to fit it too, which today's does not. The server with eight who join at once has to show it again under its own load. The pace is disproved by a square that takes its worker more than 67 ms by itself, by a worker that is done later than 200 ms after the hand-out, and by a square that is not there on the first tick that runs at D+K or later, without a wait and with no tick skipped.
2. *Every link near by is checked* for a tunnel, those that share a place included.
3. *The allowance between test points:* 3 m are proven to cover what lies between two points 4 m apart, and the rounding, if the points are worked out in 256ths of a voxel. The generator does that.
4. *The cover is tested as a whole layer of rock cells,* 2 m thick, from 7 m behind each mouth on. The test at the nodes proves it, so the film of air at the room's outline needs no bound.
5. *Joiners get the six chunks a tick,* or a share that is set aside, beside players who move. Otherwise the 23 and 110 ticks until one stands do not hold.
6. *A join outlives its wait,* which it does by 40 ticks for eight at this pace and with point 5. A longer patience or another rule for joining goes to the owner first.

**Of slice/hanging-ground:** its records say nothing of tunnels. It would have to take over that ground over a hollow the generator made counts as held, and say what happens when a player digs away the 4 m over a road.

## What is most likely wrong
- **The wait for a square** and **main roads that break off,** as said above.
- **Roads look drawn with a ruler,** until the gentle bends the owner asked for are designed. In farmland nothing makes a road bend, so it runs straight for a kilometre.
- **Very long ways.** With the wider spacings about one place in eleven has its next one farther than 1350 m off.
- **Sharp corners in places.** Where just two main roads meet and both are asphalt, one place in ten turns them by more than 30 to 53°, by seed, and the worst by 123° (seeds 5 to 22, 16.384 km a side). Places where three or more meet are not measured. It needs a real junction, or streets.
- **Corridors that never overlap** are seen, not proven. If two did, the better road would hold and the lesser would have a step in it.
- **Towns crowd the start,** though less than before. Four regions meet there, and each puts its town in its most settled country, which the start's fade makes the country round it.
- **A mouth on a slope across the road** has a wall of up to 24 m on one side.
- **Digging over a tunnel.** Nothing here says what a hole in its roof does to the road.
- **Numbers tuned on maps** may not feel right in play. The owner found the distances, cuts and tunnels right on a walk through the trial, with nothing to do and nobody in it.
