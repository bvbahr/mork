# Design

## Problem
A hunting mob steers straight at what it sees, or walks to where it last saw it (`server/src/sim.rs#step_mob`). A
wall between them, a ledge two blocks high or a staircase that turns away from the player stops it, and the rung's
pack then stands in a heap at the wall. D-ZCXI4AUT53R6AEKI settled the layers; this page settles their data, where
they run in the tick and what they cost.

## Approach

### Selection and body classes
- A hunting kind selects navigation by an optional `navigation` entry (D-SAINYWY2CZTTDPCV), which requires `hunt`.
  Its values are tuning: how far a route may drop, the edge costs, and the separation distance and weight.
- A body class is what a graph is built for. Kinds share a class only where movement and routing treat them alike:
  equal habitus box and step (radius, height, step_height) and equal `navigation` values that the graph reads (drop
  limit, edge costs). No quantisation: two kinds that differ in any of these are two classes, since a rounded box can
  admit a move the real box cannot. Classes are counted at load and fixed at freeze. Ladder edges (slice 4) become an
  ability of a class.

### Cells and transitions, from movement's own box
- zombie_1's box is 0.7 m wide (`content/packs/mork.bestiary.ts`), wider than a voxel and nearly three treads of a stair
  block, so standing and moving cannot be judged per voxel. The graph asks movement, through movement's own collider
  queries (`core/src/movement.rs#Collider`), never a copy of them:
  - **Anchor.** A cell is a column at a rest height: the height at which the class's box, centred at the cell's
    anchor, rests on the highest support under its whole footprint, the height a walk settles to. Its box at that
    height overlaps nothing. A column holds one cell per distinct rest height with clearance.
  - **Off-centre anchors** (1b, first). The anchor is the column's centre where the box fits there. Where it does not,
    the anchor is the first of a fixed list of horizontal offsets, quarter-voxel steps from the centre, nearest first,
    within half a voxel on each axis, at which the box rests clear. So a box wider than a voxel has a cell in a
    doorway its body fits. A generated building's door is two voxels wide (`core/src/world/worldgen.rs#Building`), and
    zombie_1's 0.7 m box fits its 1 m opening only with its centre within 0.15 m of the boundary between the door's
    columns, which no column centre is and a quarter-voxel offset is.
    The offset is part of the cell: transition sweeps run from anchor to anchor, a goal place is looked up by the
    cell whose anchor it stands nearest, and a pursuer steers to anchors. The offset list is fixed in code, so a
    graph stays the same on every run (D-276Z5EFVMZJ73CIW).
  - **Cells per column, with offsets.** Centred boxes share one footprint, so their rests are a support and the box's
    clearance apart (4 levels for 1.8 m, 1a's bound). Offset boxes do not: supports just left of a column at layers 0,
    5 and 10 and just right of it at 1, 6 and 11, the column itself empty, give six clear rests (1, 2, 6, 7, 11, 12)
    to a box shifted a quarter voxel either way. So from 1b the bound is one cell per voxel rest layer, 16 a column,
    held by a staggered-support fixture; a tighter bound proven across offsets may replace it at freeze. Stair blocks'
    half-layer rests reopen it in 3c.
  - **Transition.** An edge from cell A to a cell B in one of the eight neighbouring columns is legal when the box
    swept from A's anchor to B's at quarter-voxel spacing (a stair tread's run) rests at each sample, each rise between
    samples is within step_height, every sample's box is clear at its rest height and through the lift to it (movement
    checks clearance during a lift, not only at the ends), and a drop is within the class's drop limit. A diagonal is
    legal only where both straight transitions round it are. Edges are **directed**: a drop is legal down and not up.
    Each sample's lift is judged from that sample's rest height before the sample, so a diagonal that would lift on
    both axes in one sample cannot add two lifts past step_height.
  - **What is lost.** A place where the box fits at none of the listed offsets has no cell: the graph misses routes,
    never invents them.
- **Proved against movement** (1a, then 1b for the offsets): for zombie-sized fixtures (a floor, one-block rises and
  two-block walls, doorways one, two and three voxels wide, a two-voxel doorway across a chunk face, corners,
  staircases of whole blocks in each facing, up and down, straight and turning; stair blocks in 3c), every edge the
  builder admits is walked by `movement::step` from anchor to anchor, and every refused straight edge is not. 1a's
  proof showed the two-voxel doorway has no cell at column centres (movement walks it off-centre); 1b's offsets give it
  one, proved by the same fixtures.
- An edge has a kind (walk, rise, drop) and an integer cost from content; a ladder edge (slice 4) and a bash edge
  (survival-loop, D-3SOHCVQ423MB7P2D) are further kinds. Corpse ground arrives as solids movement collides with
  (B-RMV4ODXLXYLFTNGH), so cells over corpses appear with no change here.
- Unheld voxels are solid, as movement reads them, so cells at the held box's edge are conservative.

### Graph storage, per residency place and class
- One graph slot per residency place and class (`server/src/residency.rs`'s pool), built on demand when a field build
  reaches the chunk, not on hold: a player crossing a chunk edge holds 25 new chunks, and most are never routed through.
- A cell stores its rest height, its anchor's offset (from 1b), its eight out-edges as a mask, and for each edge the
  target's rest layer and chunk-layer offset (-1 to 1), so edges need no pool of their own. Edges across a chunk face
  name a cell in the neighbouring place's graph. In-edges are read as the neighbours' out-edges.
- Code: a new `server/src/nav` module over a `Solids` reader and movement's collider queries, so its tests need no sim.

### Regions and portals (4a)
- A region is a set of one chunk's cells joined by edges legal both ways; one-way edges and edges across a chunk face
  are directed links between regions (portals). Reachability over them is directed, read from the goal backwards.
- They serve replanning and scale: a build first finds the regions that can reach the goal's region, so an unreachable
  goal is known before cells are expanded, and an edit that splits a region shows as a changed link. Slice 5's
  reduced tier and sound over regions (D-ZCXI4AUT53R6AEKI) build on them.
- Not in the tracer: direct cell expansion across chunk faces already routes across a chunk boundary. 4a adds them with
  their bound (Sizing) and the replanning proof.

### Flow fields per remembered place
The owner ruled (drive-calls/2026-12-16-flow, unseen-pursuit = last-seen) that a pursuer routes to where it last saw
the player, never to an unseen player's position, and listens to re-acquire them. So a field is keyed by a place a
mob remembers, not by a player, and knows nothing of who asked for it (1a's `nav::Field` already is).
- **Goal.** A field's key is a class and a goal cell. The goal cell of a remembered place is the cell of its column,
  or the nearest below it within the class's drop limit, whose anchor is nearest the place; a place with none has no
  goal, and its pursuer steers (Pursuit). The lookup reads the remembered position only, never the player.
- **The field.** For every reachable cell of a box of places around the goal's chunk (`NavLimits.field_box`, 5 × 5 × 5
  places by default), the least route cost from that cell to the goal cell.
- **Built backwards over directed edges**: Dijkstra from the goal cell, relaxing each cell A that has a legal edge
  A → B into a settled B, with B's cost plus that edge's cost. Integer costs; neighbours in a fixed order, so a field
  is the same on every run of a build (D-276Z5EFVMZJ73CIW). A drop is thus followed down and never offered up. The
  queue is a ring of buckets, one more than the class's largest edge cost (the larger of the straight and diagonal
  costs plus the larger of rise and drop), each an intrusive doubly linked list through two per-cell links (8 B a
  cell); base costs are at least one, so every route descends.
- **The pool, per class.** `F` complete field slots and one build in progress, each class with its own build slab, as
  classes' cell counts differ. A build takes its goal when it starts and keeps it to the end. The build slab is apart
  from the slots, so a build never waits for a slot: where its result goes is settled when it completes (Placing).
- **What a pursuer holds**: its goal (from what it perceived), its route (the slot it follows, if any) and the goal of
  that route. When its goal changes (the player it sees moved to another cell, or it heard them), it keeps following
  its route, steering straight at its remembered place from that route's goal, until a field it can adopt completes.
- **Resolving a request**, each nav phase, for each pursuer whose route is not for its goal, in actor-id order:
  1. a complete slot of its class for its goal: it follows that slot (a pursuer arriving late shares a finished field);
  2. else the build in progress for its goal: it joins that build's cohort;
  3. else its goal is wanted: a fixed table per class of `capacity.actors` entries, ordered by the tick the goal was
     first wanted, then by the cell. A goal no pursuer wants any more leaves the table.
- **Cohorts.** A build keeps the pursuers that wanted its goal when it started, and those that joined it, in a fixed
  cohort table (`capacity.actors` entries). A pursuer leaves its cohort when it gives up or takes another target. On
  completion, every member still in the cohort adopts the field, even if its goal has moved on since: the field is for
  a place that member perceived, never one another pursuer saw or heard, and the member's latest goal stays its next
  request. So a running player in sight, whose cell changes before every build finishes, still gives its pursuers a
  route every build's length, a few cells behind them, and the next build starts from their latest cell.
- **The idle build** takes, in order, a dirty slot's rebuild or a wanted goal, whichever was wanted first. A slot
  marked dirty (Invalidation) is wanted from that tick, for its own goal, with its followers as the cohort.
- **Placing a completed build**, the first that applies:
  1. a rebuild of a dirty slot replaces that slot, in one step;
  2. a free slot, one no pursuer follows, lowest index first;
  3. a slot all of whose followers are in the cohort, lowest index first: they all move to the new field, so it
     replaces their old one in one step (one slot for a player in sight who keeps moving);
  4. saturated, with followers that want different goals: the slot with the fewest followers outside the cohort, then
     the lowest index. Those followers release their route, steer as without one (counted), and request their goals
     again. Every completion is thus placed, and every wanted goal is built in its turn.
- When a pursuer moves to another slot or gives up, it releases its old slot; a slot with no follower is free.
- **Work budget.** A build spends at most the content's work units a tick (Budgets), so where it stands at a tick
  follows from the inputs alone, and classes take the budget in turn, rotating with the tick.
- **When the goal is reached** and the player is not re-acquired: the pursuer steers from the goal cell to its
  remembered place and stands there, keeping its slot, while the hunt remembers (`hunt.give_up_s`, ticks without news).
  A sight or, from 1d, a noise heard gives it a new goal. When the hunt gives up, the pursuer releases its slot and
  wanders from where it stands, as today (`hunt_walks_to_last_seen_stands_and_forgets_after_give_up`).
- A field exists only while a pursuer follows it, so a quiet server pays nothing.

### Invalidation
- **Edits.** Every edit reaches the held chunks through `Sim::edit` → `Residency::edited`, whoever made it. An edited
  voxel can change any cell whose box, support or lift reads it: columns within the largest class's radius plus one
  voxel horizontally, corners included, and floors from the class's height plus one voxel below it to one above. Every
  place that box touches has its graphs marked stale, across faces, edges and corners and across chunk layers.
- **Places.** Residency reuses a place for another chunk (`Residency::hold`): the place's graphs are emptied, and its
  neighbours' graphs are marked stale, since their cross-face edges named the old chunk.
- **Fields.** A stale graph is rebuilt at the start of the next nav phase, before field work. Every field whose box
  holds a changed place is marked dirty, complete or in progress. An in-progress build that is dirty restarts for its
  goal, keeping its cohort; a dirty complete field stays in use until its rebuild, made in the build slab, replaces it
  (Placing, 1), so a sole slot is rebuilt with no second slot free.
- **Reading.** A pursuer takes a step its field offers only if the current graph has that edge; if not, it steers as
  without a route (Pursuit). So a field older than the topology can give a longer route, never an illegal move.

### Pursuit and local steering with separation (1b, separation 4b)
- **What the pursuer knows** is the hunt's, the same for every hunting kind, navigating or not, so the course
  comparison differs only in routing: its target and a remembered place. Each tick it sees the target, the place is
  the target's position then; from 1d, a noise it hears sets it too (Hearing). It is never the position of a player it
  neither sees nor hears (the owner's ruling). `hunt.give_up_s` counts ticks without news, sight or noise, as it
  counts unseen ticks today.
- So navigation matters where the remembered place is behind what steering stalls at: a player seen over a wall the
  pursuer cannot step (two blocks, 1 m, under zombie_1's 1.6 m eye), through glass, up a staircase that turns away,
  or across a chunk-boundary wall whose gap is elsewhere; and the route from the remembered place to where sight or
  hearing is regained.
- A navigating mob reads its route at its own cell and steers to the anchor of the neighbour B minimising the edge's
  cost plus B's field cost, ties broken by direction order. At the route's goal cell, or where no neighbour descends,
  it steers straight at its remembered place, as today (`steer_towards`), stopping at its reach of a seen target, or
  at `LAST_SEEN_ARRIVAL_M` of a remembered place.
- No route (no complete field for it yet, its route released by a saturated pool, an unbuilt chunk, an unreachable cell, a goal
  with no cell, a mob outside its field's box): it steers as today and the case is counted, so a missing route is
  visible and never a freeze.
- Jumps stay D-ZJUQEWFEX5COOMCE's: only where a blocked step's ledge clears.
- **Separation** (call 9): each tick the mobs' positions are bucketed into a fixed grid table; each mob is pushed away
  from mobs within its separation distance, read from its own and the neighbouring buckets in a fixed order and at
  most the content's number of candidates, so a pack in one bucket costs mobs × candidates, not mobs squared. The push
  is blended with its route direction into the one `MoveInput`. It is soft: actors still pass through each other, and
  players are not pushed.

### Hearing (1d)
The owner's ruling adds that a pursuer "will listen (and in future: use other senses like smell) to re-acquire".
This is the least hearing that makes that playable: a player who walks away out of sight is followed by their noise;
one who stops and hides is lost when the hunt gives up. It is the sim half of B-YWMVIYMZH6UXAEKA (hearing is
perception, which the server judges); nothing is played back yet.
- **A noise** is a source player, the place it was made (the player's position), a radius in metres and the tick. It
  lives one tick in a fixed table of one slot per seat, filled as players step and build, before the mobs step, and
  read by them. It is server-only: in no datagram and no save.
- **What makes one**, from content, on the player kind's optional `noise` entry: walking on ground at or above
  `step_min_speed_m_per_s` (`step_radius_m`), landing from the air (`land_radius_m`), and a place or a break by the
  player (`build_radius_m`). A player makes at most one noise a tick, the loudest. The speed threshold suppresses
  footsteps only: a player standing still makes no footsteps, but still makes a landing's or a build's noise. A player
  who stands still and neither lands nor builds is silent. The demo's values start at 6 m, 10 m and 14 m and are tuned
  in play.
- **Who hears.** A hunting kind's optional `hearing` entry (requires `hunt`) with `range_scale`. A mob hears a noise
  whose place is within the noise's radius × its `range_scale`, in a straight line: walls do not attenuate yet. Sound
  over the region graph (D-ZCXI4AUT53R6AEKI) replaces that distance rule later without changing who makes noises or
  how a mob takes one.
- **Taking it: re-acquiring only.** A mob that holds a target, seen or remembered, and sees no player this tick,
  takes a noise only from its target, matched by the target's generational handle: the noise's place becomes its
  remembered place, and the hunt's count of ticks without news restarts. It then routes there as to any remembered
  place. A noise from any other player, nearer or louder, neither changes its target nor refreshes its memory: a mob
  never acquires by sound a player it has not seen. Sight beats hearing: a mob that sees a player this tick takes its
  goal from sight, as today. A wandering mob ignores noises. Acquiring by sound, a wandering mob woken or a hunting
  mob turned to another player, is dread's and the owner's call (STATE.md, Next).
- **Cost.** One lookup a hunting mob a tick, its target's seat in the noise table, and one distance test, counted. Noises follow from inputs, so
  the code joins the determinism guard.

### Stair blocks
- **Content.** A block entry gains a required `shape`, cube or stair (PILLARS: no silent default). A stair entry
  expands at load into four palette ids, one per facing, named from its key; the expansion is structural, as block
  names are, since they number the ids (`core/src/content/blocks.rs`). Facing is the id, so a stair content places
  carries it, and the world keeps one id per voxel, as it does today. Stairs come from content only (the owner,
  drive-calls/2026-12-16-flow, player-stairs = content-only): a player's place naming a stair id is refused as a block
  no actor places (`core/src/build.rs`), and choosing one, with its facing from the look, comes with building work.
- **Gate.** Content validation refuses a stair shape until 3c, when movement, drawing, prediction and navigation are
  proven together; until then stairs exist only in test fixtures. The same rule ramps follows
  (`.work/slice/U-QK36SQWLGL4C4XC2-ramps/PLAN.md`): no block collides differently from how it is drawn or routed.
- **Shape and its bounds.** `MorkBlock` gains its shape and facing, across the C API with the capi const assertions
  (PILLARS, Agreements). Validation refuses a stair that is not solid, and one that is opaque: the mesher hides a
  neighbour's face behind an opaque block (`core/src/world/mesh.rs`), which would leave a hole behind the stair's
  open quarter. So light and sight pass a stair, as they pass glass.
- **Collision.** `Solids` answers a voxel's shape (empty, full, or a stair of a facing) instead of a flag; unheld stays
  full. The collider tests the box against a voxel's boxes: a stair is a full-footprint lower box half a voxel tall
  and an upper box over the back half to the top. A slide stops at the nearest box face, and a walk's lifts try box
  tops, not only voxel layers, so a quarter-metre tread is stepped as a whole block is. `stand`, `overlaps_solid` and
  `jump_clears_step` read the same shapes. Every `Solids` (residency, `WorldSolids`, the replica's terrain, the
  overlaid predicted view) answers from the block table, so the server and a player's prediction step the same stair.
- **Building.** A player can still break a stair and place against it: a build's aim and the rule against placing
  where an actor stands take a stair's voxel whole, as they take a glass voxel.
- **Mesh.** A stair shows up to ten quads at half-voxel bounds. Word 0 of a quad has six spare bits
  (`core/src/world/mesh.rs#Quad`), enough for a half-voxel inset along the normal and half-voxel trims of origin and
  size. `MAX_QUADS` grows for a chunk of stairs, and the workers' scratch with it, stated at freeze. A coarse mesh draws
  a stair as a cube, as coarse meshes keep plain steps.
- **Shared with ramps.** Ramps adds a ground query beside `Solids` and its own quad encoding. Two contracts are agreed
  with slice/ramps before either side implements its part: one geometry contract (what `Solids` and the ground query
  answer, read by movement, standing and this graph) and one quad encoding. Ramps' activation (its task 6) then
  verifies navigation over its ground query: cells and transitions on slopes, by 1a's movement fixtures. The lead
  carries that condition into ramps' plan.

### Sizing and freeze
- **One sizing description.** `NavSizing` is derived once at load from the loaded content: the classes from the
  navigating kinds, residency's places, the field slots, the field box, the budgets. It is passed both to allocation
  (`Sim::new`) and to accounting (`Sim::heap_bytes`, and `server/src/block.rs`'s bytes), which today receive the
  `ServerConfig` alone, so the footprint counted is the footprint made (D-NQZOY45L24TQMRQ7, D-PSG42SGCEEZ762OS).
- **The field slots, `F`,** are the server content's `capacity.nav_fields`, per class, required where a kind navigates
  (no silent default), and set at freeze into `NavLimits.fields`. The why of the demo's 8 at eight seats: a player in a
  pack's sight takes one slot, a moving one included, as each completed build replaces the slot all its followers
  leave (Placing, 3), the next being built in the build slab; a pack losing sight of a player shares the places it
  lost them at where they coincide. Past the slots, the pool releases routes rather than grow (Placing, 4), counted;
  the counter tells whether `F` needs raising or goals need joining (Risks).
- **Worst cases, per class:**
  - cells per place: 256 columns × 16, one cell per voxel rest layer (Cells per column, with offsets), held by the
    staggered-support fixture;
  - a graph: those cells at a fixed size each (rest height, anchor offset, edge mask, each edge's target layer and
    chunk-layer offset), edges included;
  - fields: `F` complete fields over the cells of one field box, and one build slab per class;
  - the build's queue: two links a cell (8 B) over the box's cells, a cell queued at most once at a time, in a ring of
    buckets one more than the class's largest edge cost, every product and sum checked at load, and the longest
    route's cost bound taken over the 16-a-column cells;
  - the wanted goals and the build's cohort: `capacity.actors` entries each;
  - the noise table (1d): one slot per seat;
  - region and portal tables (4a): stated by 4a with their bound before they are added;
  - the separation grid: `capacity.actors` entries and a fixed bucket table.
- The footprint, restated from 1a's figures (zombie_1 as the one class, a 5 × 5 × 5 box, 1,000 places) at four times
  the cells and a byte more a cell for the offset: about 46 KB a place's graph (46 MB), 2,048,000 B a field (16.4 MB
  for `F` = 8), and about 6.1 MB for the build, its queue and cohort: about 69 MB a class, against 1a's 16 MB at four
  cells a column. Measured at freeze (Risks, Footprint).
- Nothing grows: a world past a bound is a mechanism limit refused at load, never a resize. A saturated legal fixture
  (columns holding 16 cells, the staggered supports among them, every field slot full, the most classes) builds every
  graph and field in the slabs. `server/tests/allocation.rs` holds steady ticks with a pack pursuing and edits landing to zero allocations.

### Where it runs in the tick, and its cost
- `Sim::run_tick` (`server/src/sim.rs`): operator requests, joins, asks, residency, the players' steps and builds, then
  **navigation**: invalidation from the tick's edits and holds, stale graphs rebuilt, the wanted goals gathered from
  the goals the mobs took last tick, completed builds taken into their slots, then the builds' share of work; then
  `step_mobs`, where each pursuer perceives (sight, then the tick's noises), sets its goal, reads its route and the
  separation grid made from the positions as mob stepping begins. A goal set in a tick is wanted from the next, so
  nothing in navigation waits on mob stepping. Players before mobs keeps D-BN5TKHGKJBAZO7PI; the new tick code joins
  the determinism guard (D-F7KKKDRXO7MCKKZR).
- **Budgets.** One count of work units a tick covers graph builds (a transition tested), field relaxations and, from
  4a, region traversal; stale rebuilds come first and defer the build. Separation has its own bound, mobs × the
  content's candidates. A pursuer's read is a cell lookup and eight comparisons and needs no budget.
- **Cost.** The tick has 8 ms p99. A held box holds about 10,000 surface cells; a relaxation is a few tens of
  nanoseconds and a transition test a few hundred, so the default budgets aim at half a millisecond a tick, a field
  completing over a few ticks. These are estimates; 1b's run measures them.
- **Counters** in the server's stats: work units spent, graphs built, builds completed and restarted, field slots in
  use, wanted goals, routes adopted from a cohort, routes released by a saturated pool, the oldest route's age, separation candidates read, pursuits without a route, and
  from 1d noises made, noises heard and targets re-acquired by hearing.

## Alternatives considered
- One A* search per pursuer: its cost grows with pursuers, where a field shared by the pursuers of one goal does not.
- A field per pursued player, following them unseen: the owner ruled it out (last-seen); a pursuer knows only what it
  saw or heard.
- A field per pursuer: as many builds as pursuers once each lost sight at its own tick; slots shared by goal cost no
  more than that and less whenever goals coincide.
- A goal waiting for a free slot: with one slot, a pursuer following A while its player moves to B never frees A, so
  B never builds and a dirty sole slot never rebuilds. Builds go to their own slab and are placed on completion,
  releasing routes only when saturated, so every wanted goal is built in its turn.
- Assigning a completed field only to pursuers still wanting its exact goal: a running player changes cell before
  every build ends, so no one would ever adopt one. The cohort adopts it.
- Following a field for a place another pursuer saw: knowledge the pursuer never perceived (the owner's ruling).
- Narrowing navigation's box to fit two-voxel doors: invents routes the body cannot take. Widening the generated
  doors, or narrowing zombie_1: fixes one generator and leaves openings players build unrouted, or changes the body
  everywhere; both are the owner's, and off-centre anchors need neither.
- Hearing over the region graph now: D-ZCXI4AUT53R6AEKI's attenuation needs 4a's regions and tuning beyond the rung;
  a straight-line radius is the least that re-acquires, and the rule it is read through is the one later replaced.
- Noise waking wandering mobs, or turning a hunter to a player it never saw: acquiring by sound changes how every
  zombie near a player behaves; it is dread's, and the owner's call.
- Hierarchical field tiles (portal costs, then per-chunk tiles on demand): less work at 256 pursuers, more machinery now; 4a's regions are what it would build on if slice 5's counters ask.
- Graphs built for every chunk as it is held: pays on every chunk crossing for chunks no route uses.
- A navmesh of polygons: every voxel edit re-cuts polygons, where cells follow the grid.
- Body classes by rounded boxes: a rounded box admits moves the real one cannot.
- Standability judged per voxel: a 0.7 m box spans three treads; only movement's box answers it.
- Neighbour by field value alone: ignores the cost of entering it.
- A field rebuilt whole in one tick: a full box costs milliseconds at once; a work budget spreads it deterministically.
- A build retargeted as the player moves: it may never complete.
- Pairwise separation, or every neighbour in a bucket: quadratic when a pack shares a bucket.
- Boids' alignment and cohesion, or hard collision between actors: not asked, and call 9 rules out the second.
- A per-voxel state channel for facing: none exists (slice/ramps designs one), and four ids need none.
- A taller `step_height` for stairs: D-4DJW22T654YXHX4K forbids it.
- Stairs drawn as models beside the terrain: a second draw path where the terrain is one paged draw (D-ZS43UVPNS5JBWJAV).
- Opaque stairs: the mesher would hide the neighbour's face behind the stair's open quarter.
- A new world-placement mechanism for the tracer's demo: generated buildings already give walls and doorways.

## Risks & open questions
- **The tick is already over budget with hunters.** Told's unchanged-sender baseline was 13,951 µs p99 with 32
  hunters, from perception's floods (B-YHZKS4NJBEIHOW4T). Navigation's share is read from its counters beside the tick,
  not from the total; the scale gate stays slice 5's.
- **Transition tests may cost more than estimated.** A swept box per edge is several collider queries; 1a's module
  tests count them and 1b's run measures them. If graph builds dominate, the remedy is fewer samples proven equal by
  1a's fixtures, not a second collision model.
- **Edits restart builds.** Edits landing in a field's box every few ticks restart its build each time; the complete
  field stays in use with its steps checked, and the restart counter shows it. Slice 5's edit burst measures it.
- **Field staleness.** Several goals taking turns under one budget leave a route several ticks behind a running player
  in sight. Pursuers steer straight from the route's goal at what they see, and the counters show the age; the budget
  is content.
- **Distinct goals past the slots.** A pack whose members lose sight one by one holds as many goals as members, and at
  slice 5's 64 pursuers a site, more than `F`. Saturation releases routes, which the released-routes counter shows.
  The remedy, built only when it shows, is joining: a pursuer whose goal a complete field reaches within a content cost adopts that field and steers the rest.
- **The memory bounds unseen travel.** `hunt.give_up_s` (5 s for zombie_1) counts from the last sight or noise, so an
  unseen route longer than about 15 m at walk speed is given up mid-way. Today it counts from sight alone; 1d extends
  it to a heard noise. The courses are laid within it; whether it should count from arrival instead is the owner's
  (STATE.md, Next).
- **Off-centre anchors cost proof work.** Each offset tried is a collider query, and a doorway cell's transitions
  sweep from an off-centre anchor; 1a's fixtures, the slab bound (now 16 a column) and the transition count are
  re-proved in 1b.
- **Slice/ramps** changes the same two places; the contracts above are agreed first, and the lead orders flow's 3a and
  3b against ramps' tasks 3 and 4.
- **Footprint.** Sixteen cells a column quadruples 1a's slabs to about 69 MB a class (Sizing), most of it graphs for
  every resident place. The figure at freeze decides among the remedies, each its own proof: a tighter cell bound
  proven across offsets, fewer graph slots than places recycled by use, or a narrower cost type.
