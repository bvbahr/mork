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
  - **Anchor.** A cell is a column's centre at a rest height: the height at which the class's box, centred there,
    rests on the highest support under its whole footprint, the height a walk settles to. Its box at that height
    overlaps nothing. A column holds one cell per distinct rest height with clearance.
  - **Transition.** An edge from cell A to a cell B in one of the eight neighbouring columns is legal when the box
    swept from A's anchor to B's at quarter-voxel spacing (a stair tread's run) rests at each sample, each rise between
    samples is within step_height, every sample's box is clear at its rest height and through the lift to it (movement
    checks clearance during a lift, not only at the ends), and a drop is within the class's drop limit. A diagonal is
    legal only where both straight transitions round it are. Edges are **directed**: a drop is legal down and not up.
  - **What is lost.** A place where only an off-centre box fits (a gap narrower than its box at the centre) has no
    cell: the graph misses routes, never invents them.
- **Proved before the layout is fixed** (1a): for zombie-sized fixtures (a floor, one-block rises and two-block walls,
  doorways one and two voxels wide, corners, staircases of whole blocks and of stair blocks in each facing, up and
  down, straight and turning), every edge the builder admits is walked by `movement::step` from anchor to anchor, and
  every refused straight edge is not. If stair-block courses need off-centre anchors, 1a changes the anchor rule then.
- An edge has a kind (walk, rise, drop) and an integer cost from content; a ladder edge (slice 4) and a bash edge
  (survival-loop, D-3SOHCVQ423MB7P2D) are further kinds. Corpse ground arrives as solids movement collides with
  (B-RMV4ODXLXYLFTNGH), so cells over corpses appear with no change here.
- Unheld voxels are solid, as movement reads them, so cells at the held box's edge are conservative.

### Graph storage, per residency place and class
- One graph slot per residency place and class (`server/src/residency.rs`'s pool), built on demand when a field build
  reaches the chunk, not on hold: a player crossing a chunk edge holds 25 new chunks, and most are never routed through.
- A cell stores its rest height, its eight out-edges as a mask, and for each edge the target's level in the neighbour
  column, so edges need no pool of their own. Edges across a chunk face name a level in the neighbouring place's
  graph. In-edges are read as the neighbours' out-edges.
- Code: a new `server/src/nav` module over a `Solids` reader and movement's collider queries, so its tests need no sim.

### Regions and portals (4a)
- A region is a set of one chunk's cells joined by edges legal both ways; one-way edges and edges across a chunk face
  are directed links between regions (portals). Reachability over them is directed, read from the goal backwards.
- They serve replanning and scale: a build first finds the regions that can reach the goal's region, so an unreachable
  player is known before cells are expanded, and an edit that splits a region shows as a changed link. Slice 5's
  reduced tier and sound over regions (D-ZCXI4AUT53R6AEKI) build on them.
- Not in the tracer: direct cell expansion across chunk faces already routes across a chunk boundary. 4a adds them with
  their bound (Sizing) and the replanning proof.

### Flow field per pursued player
- One field per pursued player and class: for every reachable cell of the player's held box (the residency's reach
  around their chunk), the least route cost from that cell to the goal cell.
- **Built backwards over directed edges**: Dijkstra from the goal cell, relaxing each cell A that has a legal edge
  A → B into a settled B, with B's cost plus that edge's cost. Integer costs and a bucket queue; neighbours in a fixed
  order, so a field is the same on every run of a build (D-276Z5EFVMZJ73CIW). A drop is thus followed down and never
  offered up.
- **Goal snapshot.** A build takes the goal cell when it starts and keeps it to the end. The goal is the cell under
  the player's feet, or the last one they stood on while they jump or fall. Where the player moves while a build runs,
  only their latest cell is kept as the next goal; the next build starts from it when this one completes. A build is
  finite work, so a player who never stops still gets a field every build's length.
- **Work budget.** Builds take turns, one in progress at a time, in seat order rotating with the tick, as residency's
  loads do (`Residency::first_seat`). A build spends at most the content's work units a tick (Budgets), so where it
  stands at a tick follows from the inputs alone. The complete field stays in use until the next replaces it.
- **When a field is rebuilt:** the player's cell changed, or the field is marked dirty (Invalidation).
- A field exists only while a mob pursues the player, so a quiet server pays nothing.

### Invalidation
- **Edits.** Every edit reaches the held chunks through `Sim::edit` → `Residency::edited`, whoever made it. An edited
  voxel can change any cell whose box, support or lift reads it: columns within the largest class's radius plus one
  voxel horizontally, corners included, and floors from the class's height plus one voxel below it to one above. Every
  place that box touches has its graphs marked stale, across faces, edges and corners and across chunk layers.
- **Places.** Residency reuses a place for another chunk (`Residency::hold`): the place's graphs are emptied, and its
  neighbours' graphs are marked stale, since their cross-face edges named the old chunk.
- **Fields.** A stale graph is rebuilt at the start of the next nav phase, before field work. Every field whose box
  holds a changed place is marked dirty, complete or in progress. An in-progress build that is dirty restarts from the
  latest goal; a complete one stays in use until its rebuild completes.
- **Reading.** A pursuer takes a step its field offers only if the current graph has that edge; if not, it steers as
  without a route (Pursuit). So a field older than the topology can give a longer route, never an illegal move.

### Pursuit and local steering with separation
- **What the pursuer knows** is the hunt's, the same for every hunting kind, navigating or not, so the course
  comparison differs only in routing. Whether a hunt keeps the player's current position while it remembers them
  unseen (`hunt.give_up_s`), or only where it last saw them, is the owner's call (STATE.md, Next), taken before 1b.
  With the current position, the field's goal is the player; with only the last seen place, the design must change
  to fields per remembered place, which the milestone's "keeps after them once out of sight" does not read as.
- A navigating mob reads its field at its own cell and steers to the anchor of the neighbour B minimising the edge's
  cost plus B's field cost, ties broken by direction order. At the goal cell, or where no neighbour descends, it
  steers straight at the target position it knows, as today (`steer_towards`), stopping at its reach.
- No route (no complete field yet, an unbuilt chunk, an unreachable cell): it steers as today and the case is counted,
  so a missing route is visible and never a freeze.
- Jumps stay D-ZJUQEWFEX5COOMCE's: only where a blocked step's ledge clears.
- **Separation** (call 9): each tick the mobs' positions are bucketed into a fixed grid table; each mob is pushed away
  from mobs within its separation distance, read from its own and the neighbouring buckets in a fixed order and at
  most the content's number of candidates, so a pack in one bucket costs mobs × candidates, not mobs squared. The push
  is blended with its route direction into the one `MoveInput`. It is soft: actors still pass through each other, and
  players are not pushed.

### Stair blocks
- **Content.** A block entry gains a required `shape`, cube or stair (PILLARS: no silent default). A stair entry
  expands at load into four palette ids, one per facing, named from its key; the expansion is structural, as block
  names are, since they number the ids (`core/src/content/blocks.rs`). Facing is the id, so a block placed by content or
  by a build carries it, and the world keeps one id per voxel, as it does today.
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
- **Building.** A build's aim and the rule against placing where an actor stands take a stair's voxel whole, as they
  take a glass voxel.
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
  navigating kinds, residency's places, the seats, the budgets. It is passed both to allocation (`Sim::new`) and to
  accounting (`Sim::heap_bytes`, and `server/src/block.rs`'s bytes), which today receive the `ServerConfig` alone, so
  the footprint counted is the footprint made (D-NQZOY45L24TQMRQ7, D-PSG42SGCEEZ762OS).
- **Worst cases, per class:**
  - cells per place: 256 columns × the most rest heights a 16-voxel column can hold for the class's height (a support
    voxel and the clearance above it per level; 4 for 1.8 m);
  - a graph: those cells at a fixed size each (rest height, edge mask, edge levels), edges included;
  - fields: one complete field per seat and class over the cells of one held box (residency's places per player),
    plus one in-progress field shared by all, since one build runs at a time;
  - the bucket queue: one, a cell pushed at most once per in-edge, so eight times the box's cells, in a ring of
    buckets one more than the largest edge cost;
  - region and portal tables (4a): stated by 4a with their bound before they are added;
  - the separation grid: `capacity.actors` entries and a fixed bucket table.
- Estimates for one class at eight players, to be replaced by the figures at freeze: about 4 KiB a place and 4 MiB of
  graphs over 1,000 places; about 256 KiB a field and 2.3 MiB for nine; 4 MiB of queue.
- Nothing grows: a world past a bound is a mechanism limit asserted at load from the class's height, never a resize.
  A saturated legal fixture (every column holding the most levels, every seat pursued, the most classes) builds every
  graph and field in the slabs. `server/tests/allocation.rs` holds steady ticks with a pack pursuing and edits
  landing to zero allocations.

### Where it runs in the tick, and its cost
- `Sim::run_tick` (`server/src/sim.rs`): operator requests, joins, asks, residency, the players' steps and builds, then
  **navigation**: invalidation from the tick's edits and holds, stale graphs rebuilt, then the in-progress build's
  share of work; then `step_mobs`, where each pursuer reads its field and the separation grid made from the positions as
  mob stepping begins. Players before mobs keeps D-BN5TKHGKJBAZO7PI; the new tick code joins the determinism guard
  (D-F7KKKDRXO7MCKKZR).
- **Budgets.** One count of work units a tick covers graph builds (a transition tested), field relaxations and, from
  4a, region traversal; stale rebuilds come first and defer the build. Separation has its own bound, mobs × the
  content's candidates. A pursuer's read is a cell lookup and eight comparisons and needs no budget.
- **Cost.** The tick has 8 ms p99. A held box holds about 10,000 surface cells; a relaxation is a few tens of
  nanoseconds and a transition test a few hundred, so the default budgets aim at half a millisecond a tick, a field
  completing over a few ticks. These are estimates; 1b's run measures them.
- **Counters** in the server's stats: work units spent, graphs built, builds completed and restarted, the complete
  field's age, separation candidates read, and pursuits without a route.

## Alternatives considered
- One A* search per pursuer: its cost grows with pursuers, where a field shared by a player's pursuers does not.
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
- **Field staleness.** Eight pursued players taking turns under one budget leave a field several ticks behind a
  running player. Pursuers steer straight at the goal cell, and the counters show the age; the budget is content.
- **Slice/ramps** changes the same two places; the contracts above are agreed first, and the lead orders flow's 3a and
  3b against ramps' tasks 3 and 4.
- **Footprint.** A few MiB a class plus the queue; the figure at freeze decides whether cells need a tighter bound.
