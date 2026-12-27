# Design: spots

How content names a bed or a counter in a house the generator has put up, and how a person gets there. The formats of
plans, map and ground were read on `task/building-plans` at 2122c51ec, not run. Figures marked *reckoned* are nobody's
measurement.

## What decides the design

- **Plans are shared, spots aren't.** `buildings.json` goes to every client and enters the structural identity. Where a
  bed stands for the rules is the server's alone, and a game wants to say it of a plan from the base pack.
- **A house is drawn by lot.** Plan, layout, look, stretch, mirror and turn follow from the seed. So does whether a
  place has a given house at all.
- **Two places are seldom joined by one road.** Each square of the map holds a place or a crossroads, and roads run
  between neighbouring squares. So from one place to the next it often goes over crossroads.
- **A square's list has the whole course of each road that touches it** (`map/road.rs#LinkRoad`: ends, side and height
  at every station). The lists of a road's ends are enough to know it, but to look at the ground every square it
  crosses is needed.
- **One-day has the ways already:** lines between spots, cut into pieces, with a table of which way comes next. This
  slice fills those from the world, and invents no second walk.

## The shape in short

1. **Content draws spots, things and rooms over a plan,** storey by storey, in a file of the server.
2. **Content names the houses it needs** by place and plan. The server finds them from the seed as it starts, and says
   what is missing if they aren't there.
3. **A name is a key:** `smithy.bench`. A spot in a house is from there on what a spot placed by hand is.
4. **A net of ways:** indoors to the front, from the front to the road, along roads over crossroads. Found once at the
   start, held as one-day's ways and pieces.
5. **The save keeps which house each name was,** and is refused if it is another now.

## Drawn over a plan

`society.json` has `plans`, by the plan's key in `buildings.json`. For each storey, by the key the plan gives it, there
are rows of the plan's own size, before stretch, mirror and turn. Every letter but `.` is explained beside them. The
housing on a roof (`bulkhead`) is a storey with a grid and a place of its own, and can't be drawn over: a storey that a
layout uses for it is refused.

| A letter says | How it is drawn |
|---|---|
| `spot`: a key, with `faces`, a direction of the plan, and what one-day and goods give a spot (`room`, `goods`, `owner`, `open`) | exactly one square of 2 × 2 cells. A body stands in its middle |
| `thing`: a key, a kind of thing, `up`, how many voxels above the storey's floor, 0 if it says nothing | exactly one cell |
| `in`: the key of a room | any number of cells, alone or with one of the two above |

2 × 2 cells are a metre, which is what the plans' own check asks for a body, and a middle stays one under mirror and
turn. A corner wouldn't. A direction turns and mirrors along with the plan.

**In a stretch.** A spot or thing in a band that repeats stands in the *first* copy. For this there is one function
beside `stretch_anchor`, as that one puts a cell within a band into the last. A 2 × 2 square lies wholly in a band or
wholly outside it. A room's cells are found the other way, by `unstretch_coord`, so every copy belongs to it.

**Refused at load,** each by plan, layout and key:
- a plan, storey or kind of thing that isn't there, a storey used as a roof's housing, rows of another size, a letter
  not explained or never drawn
- a spot that isn't one 2 × 2 square, or a thing that isn't one cell; two of them on one cell
- a key twice in one layout, also by a storey that the layout has twice
- layouts of a plan that don't all have the same keys. Else a house would lose its bed by lot
- a thing in a cell that isn't air, or in one that a door's leaf or the way through a door needs
- a spot nobody can stand at, or that can't be reached and left on foot (below)
- a room with a gap (below)

The voxels for this come from `sample_voxel` for each layout, each choice of stretches and both mirrors, with the things
in their cells. The ground it asks for is the floor's height. Turns are left out, as they change no neighbour of a cell.
Only plans that content draws over are looked at. *A spot on a porch* isn't possible, as porches lie outside a plan's
grid. Nobody needs one yet.

**On foot, both ways.** A flood from the front entrance's landing, a body of 2 × 2 cells and 4 high, going to the four
sides, with a step of one voxel at the most, up or down. On a step the body needs its height above the *higher* of the
two floors, over the cells of both. So whatever can be gone can be gone back. It is `validate/reach.rs`'s, with two
differences: it asks for a block's shape and not only whether there is one, as doors get leaves and porches posts, and a
door counts as standing open. Ladders don't count: one-day has a body at a height all along a piece, and none on a
ladder. So a spot that only a ladder leads to is refused.

**A room is closed** by the plan alone: things are left out for this, as one can go or look otherwise, and every door is
sealed. It is closed if a cube of 2 × 2 × 2 cells of air, moved from cell to cell in any direction, up and down too,
gets from the room's cells to no cell outside it. Then the doors are opened, and it has to get to wherever in the room
there is place for it, by doors between two of its own cells. So a room of two halves joined by nothing is refused, and
a hatch in the ceiling is a gap, also with a chest in it. A hole one cell wide isn't, as nobody fits through. The doors
between the room and anything else are kept as the room's doors, which slice/away locks. This says that a plan draws a
sensible room. What is left alone in it hangs on claim and lock and not on its walls (milestone's DESIGN.md).

## The houses content names

```
district: {
  places: {
    town: { kind: "town" },
    village: { kind: "village", from: "town", within_m: 1500 },
  },
  houses: {
    smithy: { place: "town", plan: "shop" },
    inn: { place: "town", plan: "block" },
  },
}
```

**Places** are resolved in the order in which each names the one before, equal ones by key. The first is the one of its
kind nearest to the world's start, on a straight line. Each other one is the nearest of its kind by road from its
`from`, not taken yet, and no farther than `within_m`. By road means over the map's links, crossroads included, by the
links' straight lengths. `map/links.rs#partners` has those without building a list, but about one link in twenty has no
road, as neither place asks for one or no kind of road can go there. Such a link is no way. Only the list of a square at
either end tells (`List::road_line` gives none), so the search asks it of each link it would take. Of two alike it is the
one with the lower square. The search goes at most four squares out from the first place, so it
asks for at most 81 places.

**Houses.** Those of one place and one plan are lined up by how far their front is from the place's middle, then by x
and z. Content's houses of that place and plan get them in the order of their keys, the nearest first. A house that
nobody names stands there and has no spots. Lone houses out in the country can't be named. A kind of place with a
single house does as well.

**If something is missing** the server doesn't start, and says so: "the world of seed … has 2 houses of plan shop in
`town`, content names 3". No other seed is tried by itself. The game's content gives the seed of a new world, as today
(`terrain_seed`), and `mise run find-district` goes through seeds and prints those that have it all, with the hours it
takes to walk from place to place. So who writes content sees at once whether a day can work.

**A house's `key.spot` is its name everywhere:** in a role's day, in a post, a job, an errand, a rule. Spots of houses
and those placed by hand stand in one list by the order of their keys, and all that goes by "the rank of its key" goes
on as it is. A key by hand has no dot. The same holds for things and rooms. Whether a spot is `indoors`, and where, is
what use-and-ask asks for who hears whom: in a house it is the spot's room, and the house itself for spots in none.

## The net of ways

**Nodes** are the spots, the fronts of houses, the middles of places and crossroads, and the joints where ways part.
**Ways** are lines between two nodes, as one-day has them. Four steps make them, all in whole numbers:

1. **Roads.** For any two places of the district the shortest line of links that have a road between them. All links on
   any of them are taken, each once. Its line is the middle of the road, from its stations, with a point every 4 m. The
   road's own height only says which surface is meant, on a hill or in a tunnel under it: where two roads overlap, the
   ground lies between their heights. So at each point the height is that of the ground a body stands on, the nearest
   to the road's. Then the whole line is looked at, both ways. Where it can't be walked, the search of step 2 goes
   round, from the last good point to the next one, at most 32 m to either side. If that finds nothing, the server
   doesn't start and names the road's two squares and the place. In a place, a road that leads elsewhere is taken as
   far as its tread lies on the place's level ground.
2. **From the roads to the fronts.** One search in each place, outward from all points of its roads' middles, over the
   voxel columns of its level ground and one plot more, by the same steps as indoors, until every named house's front
   is found. It reads what really stands there: other houses, their steps, later fences and poles.
3. **From the front to the spots.** The same search in each named house, from its landing.
4. **Joints and lines.** The ways that a search found from its root make a tree. It is cut at every spot, front and
   parting, so no stretch is held twice. Where a tree meets a road, the road is cut too. Then each line between two
   nodes is drawn straighter: a point is left out if the straight line can be walked both ways. That is one-day's own
   look at each piece, and from piece to piece the rule above for a step: the body fits at the higher height over the
   columns of both. The same is asked of the lines that nothing was left out of, so none is in the net that wasn't
   looked at whole.

*The search* goes to the four sides only, and the slants come with step 4. Of equal steps it takes the lower x, then z,
then y. So the net follows from seed, content and code, on every machine. What a player has changed doesn't enter it: it
is looked for in the ground as generated. After that every piece is looked at in the world as it is, and one with a wall
across it is barred, as in one-day.

**From one spot to another** in one house the way goes to where the two part and not over the front. It isn't always the
shortest: through a door between two back rooms nobody goes if both are nearer by the hall. That is the price of a tree,
and nobody walks through a wall for it.

**Every point lies on a corner of four voxel columns,** the roads' points rounded to the nearest. The middle of a spot is
one, and so is each place a search gets to. So no way is shorter than half a metre, measured across, and nothing has to
be put together for being too near: a bed may stand right over a counter, with the stairs between them. One-day needs a
least length for its trips to come to an end, and takes half a metre too, where it was a metre.

**The table of next ways** has one entry for each pair of nodes: which way to take first. It is filled by a search from
each node, on one common order for ties. The row of a person keeps where they are bound and the way they are on, and
asks the table at each node.

## Held against ways asked for when a trip begins

| | The table at the start | A search as somebody sets out |
|---|---|---|
| Memory | 2 bytes a pair: 512 KiB at 512 nodes | the search's own, some 10 KiB |
| Each trip | a read at each node | a search, *reckoned* some 50 µs, on the tick |
| Thirty days without a world | reads | *reckoned* 300,000 searches, 15 s more for each run |
| Square asked for | none | none |

The net itself is the same in both, and it is the net that costs: the squares and the searches in the ground. The table
wins, as the long runs are what the game is judged by. *With a thing that bars a
way for some* the search is needed all the same, over the same net and without the barred piece. The slice that brings
such things writes it.

Asking for the *ground* only when somebody sets out loses for another reason: they wait until squares are built, so
a day would depend on how busy the machine is.

## What it costs at the start

| | How many | *Reckoned* |
|---|---|---|
| Squares built, ground and houses | those that the roads cross, some 15 | 0.7 s in a row at the map's caps, where one took 48.8 ms on the reference machine |
| Search in a place | 5, each over some 260,000 columns for the largest kind | 0.1 s each |
| Search in the houses | 30 | under 10 ms |
| Nodes and ways | 300 to 400 | |
| Pieces | 8 km of ways, 4 to 6 a metre: 40,000 at 8 bytes, 320 KB | 0.1 s to look at |
| Plans checked | those drawn over, each layout and stretch | 50 ms |

Up to some 1.5 s at each start, so. The squares may be built on the machine's other cores, as the server has no tick
yet. *The bound:* 2 s on the reference machine with the first game's district, measured. If it takes longer, the net is
kept in a file beside the world, under the hash of what it follows from.

`server.json` has the capacities: `nodes` (512), `ways` (1,024) and `pieces` (65,536). The tables are made once with the
block. What a world needs beyond them stops the start with the number needed. What the searches use is given back
before that. None of the squares is held afterwards, so **no trip asks for one**.

## In the save

- **Structural,** in the save identity: the drawings over plans, with each key and cell; the district's places and
  houses, by key; spots, things and rooms by hand as before. *Tuning:* `faces`, and all that was tuning in one-day.
- **The houses as they were found:** for each its key, the plan's, where it stands, layout, stretch, mirror and turn. At
  the start they are found again, and a difference refuses the save: "`smithy` stood at …, and is at … now". Identity
  and seed should rule that out already. This catches what they can't: a generator that changed and whose version
  didn't.
- **Ways drawn by hand and ways of the net are two kinds.** One by hand is structural by its key and two spots, and is
  held to one-day's rules: gone, the save is refused; its points moved, the trip goes on. One of the net has no key. A
  row names it by its number, and the save has the net's hash.
- **Another hash of the net** is no refusal, as its code may change without a new world. The reader looks at identity
  and houses first, then at the hash, and only then at the ways in the rows. If the hash differs, whoever is on a way of
  the net is at the spot they were bound for, at the moment the rows were stepped to, also if they were held or had
  given up. The spot is checked as any other. The log says how many. Trips on ways by hand stay as they are.

So the save doesn't rest on a house's number in its square's list. The pin on that list stays with slice/buildings, for
the generator's own sake.

## Where it is written

| | |
|---|---|
| `core/src/world/buildings/mod.rs` | the first copy of a cell in a stretch, beside `stretch_anchor` |
| `core/src/world/map/` | a road's course as points with heights, for a pair of squares; `LinkRoad` stays the map's own |
| `server/src/society/drawings.rs` | the drawings over plans, and their check |
| `server/src/society/district.rs` | places and houses from the seed |
| `server/src/society/net.rs` | the searches, joints, lines and the table |
| `server/src/society/ways.rs` | one-day's, filled by hand or by the net |

## How it is tested

| | |
|---|---|
| Every refusal above, each with a plan that has just that fault | the words name plan, layout and key |
| The five shipped plans' variants with a drawing for a test: a spot and a thing in a band, before and behind one | the cell in the world leads back by `inverse_xz` and `unstretch_coord` to the drawn one, and lies in the first copy |
| A room with a door, one with two halves, a hatch, a hole of one cell and one of two | closed, or refused by name |
| A spot behind a drop of two voxels, one behind a ladder | refused, as nobody gets back up |
| A slanted line past a stair's corner under a low lintel | not drawn straight, and what is drawn can be walked both ways |
| Two roads ten voxels apart in height where they overlap, one in a tunnel under another, a road with a rock on it, and one with a wall right across | walked on the ground that is there, round the rock, and refused by its squares and place |
| A bed right over a counter; two spots side by side | two nodes with the stairs between; a way of a metre |
| A gap of two cells with a chest in it; a storey used as a roof's housing | refused by name, both |
| 1,000 seeds: district found or not, squares built in rising, falling and mixed order | the same houses, bit for bit. A pinned hash for one seed, the same on every platform of the CI |
| On a found world: from every spot to every other by the table | arrives, by ways that join, no longer than the shortest over the net, which a plain search in the test works out |
| Every piece of that net on the generated ground | can be walked |
| A trip from bed to bench two places on, watched by a player who goes along, and unseen | the same moment of arrival, bit for bit |
| Squares asked for during thirty days without a player | none |
| A save of before: a spot moved, renamed, gone; a house that stands elsewhere; hours changed | refused by name four times, and taken |
| A save with four on a trip, under another hash of the net: going, held and given up on the net, and one on a way by hand | three are at their goal and the log says three, the fourth goes on |

## Tasks

1. **drawings:** the format, the function beside `stretch_anchor`, the check. It needs the plans on main, no world.
2. **district:** places and houses from the seed, `find-district`, the houses in the save.
3. **net:** roads, searches, joints, the table, its hash in the save. After one-day's persons-on-facets, whose look at a
   piece it uses.
4. **spots-measured:** the start on the reference machine, the hours between places, and a person seen walking from
   their bed to a bench in the next place.

The drawings for the game's own houses come last, once the owner has settled rooms and stairs of the plans.

## What could still go wrong

- *Distances.* The least that the shipped world keeps places apart is 900 to 1,900 voxels, by district, which is 450 to 950 m. A road
  can be longer. A day is an hour and a half. At 1.4 m a second 450 m are over five minutes, or 1.4 hours of game time,
  and 950 m take three, before any bend. So few persons go far on a day, or the game's own world has the
  places nearer. `least` is content, and so is the pace. `find-district` prints the hours, and it is weighed when
  content for the first step is written.
- *Everybody walks in the middle of the road.* It is one line. When vehicles share it, it needs a line at the side. The
  points of ways are tuning, so that costs no save.
- *Yards to come.* A fence without a gap leaves a house without a way, and the server says so at the start. Who draws
  the yards has to leave one.
- *The time at the start* is reckoned from one figure for squares and guesses for the rest.
