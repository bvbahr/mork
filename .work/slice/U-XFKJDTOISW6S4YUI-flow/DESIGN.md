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
  - **Corner anchors** (1b; the owner ruled keep-real-body, drive-calls/2026-12-16-flow-body). A class's anchor is
    the column's centre or its low corner, by its lattice: a box over one voxel and at most two wide (zombie_1's
    0.7 m) takes corners, any other takes centres, decided at load from the box (`BodyClass::lattice`). A corner
    box reads a fixed 2 x 2 columns, so a generated building's two-voxel door (`core/src/world/worldgen.rs#Building`),
    whose middle is a voxel boundary, has a lane of cells down it, and a one-voxel gap none (Body for doorways).
    One function places an anchor (`nav::graph::anchor`): transition sweeps run from anchor to anchor, a pursuer
    steers to anchors, and a goal place or a pursuer's own place is looked up among the four corners of the column
    its centre is in, nearest first, then in a fixed order (`columns_near`), preferring a cell resting at its feet's
    layer, else the highest below, so the lookup is total for a box standing anywhere and graphs and lookups are the
    same on every run (D-276Z5EFVMZJ73CIW).
  - **Cells per column.** Every anchor's box has the one footprint, so rests are a support and the box's clearance
    apart (4 levels for 1.8 m, 1a's bound), with no offset stored. Stair blocks' half-layer rests reopen it in B-M2JZ2DIJE4SPQOWB.
  - **Transition.** An edge from cell A to a cell B in one of the eight neighbouring columns is legal when the box
    swept from A's anchor to B's at quarter-voxel spacing (a stair tread's run) rests at each sample, each rise between
    samples is within step_height, every sample's box is clear at its rest height and through the lift to it (movement
    checks clearance during a lift, not only at the ends), and a drop is within the class's drop limit. A diagonal is
    legal only where both straight transitions round it are. Edges are **directed**: a drop is legal down and not up.
    Each sample's lift is judged from that sample's rest height before the sample, so a diagonal that would lift on
    both axes in one sample cannot add two lifts past step_height.
  - **What is lost.** A route along a lane the corners do not make: the graph misses routes, never invents them.
    Variable off-centre anchors (Alternatives) are the fallback should a proof find one that matters.
- **Proved against movement** (1a, then 1b for the corners): for zombie-sized fixtures (a floor, one-block rises and
  two-block walls, doorways one, two and three voxels wide, a two-voxel doorway across a chunk face, corners,
  staircases of whole blocks in each facing and two voxels wide, up and down, straight and turning), every edge the builder admits is walked by `movement::step` from anchor to anchor, and every refused straight
  edge is not; and on those fixtures every place sampled where movement's box stands has a cell at one of the four
  corners of its column at that rest. 1a's proof showed the two-voxel doorway has no cell at column centres; the
  corners give it one, proved by the same fixtures.
- An edge has a kind (walk, rise, drop) and an integer cost from content; a ladder edge (slice 4) and a bash edge
  (survival-loop, D-3SOHCVQ423MB7P2D) are further kinds. Corpse ground arrives as solids movement collides with
  (B-RMV4ODXLXYLFTNGH), so cells over corpses appear with no change here.
- Unheld voxels are solid, as movement reads them, so cells at the held box's edge are conservative.

### Graph storage, per residency place and class
- One graph slot per residency place and class (`server/src/residency.rs`'s pool), built on demand when a field build
  reaches the chunk, not on hold: a player crossing a chunk edge holds 25 new chunks, and most are never routed through.
- A cell stores its rest height, its eight out-edges as a mask, and for each edge the
  target's rest layer and chunk-layer offset (-1 to 1), so edges need no pool of their own. Edges across a chunk face
  name a cell in the neighbouring place's graph. In-edges are read as the neighbours' out-edges.
- Code: a new `server/src/nav` module over a `Solids` reader and movement's collider queries, so its tests need no sim.

### Regions and portals (carried to horde's slice 5)
Carried to horde's slice 5 with their first consumer (owner, drive-calls/2026-12-17-flow-regions, slice-5); flow
builds none of it. The section stays as that slice's starting design, beside the plan carried to horde's PLAN.md
(section 5, "Carried from flow"), where "PLAN.md, 4a-ii/4a-iii" below now points.
- A region is a set of one chunk's cells joined by edges legal both ways; one-way edges and edges across a chunk face
  are directed links between regions (portals). Reachability over them is directed, read from the goal backwards.
- They serve replanning and scale: a build first finds the regions that can reach the goal's region, so an unreachable
  goal is known before cells are expanded, and an edit that splits a region shows as a changed link. A build ends
  unreachable only when every member of its cohort stands, by its own position, in a region not visited; each then
  holds a refusal that leaving its region, an edit or a new goal lifts (PLAN.md, 4a-iii). Slice 5's
  reduced tier and sound over regions (D-ZCXI4AUT53R6AEKI) build on them.
- Not in the tracer: direct cell expansion across chunk faces already routes across a chunk boundary. Slice 5 adds them with
  their bound (Sizing), its two open findings beside them in horde's PLAN.md. The prepass does not prune the relaxation, which a backward search
  already limits to cells that reach the goal; so the owner moved regions to slice 5's first consumer.

### Flow fields per remembered place
The owner ruled (drive-calls/2026-12-16-flow, unseen-pursuit = last-seen) that a pursuer routes to where it last saw
the player, never to an unseen player's position, and listens to re-acquire them. So a field is keyed by a place a
mob remembers, not by a player, and knows nothing of who asked for it (1a's `nav::Field` already is).
- **Goal.** A field's key is a class and a goal cell. The goal cell of a remembered place is found among the corners
  of its column (Cells and transitions): a cell resting at the place's layer, else the highest below it in its place,
  else in the place under, whose anchor is nearest; a place with none has no goal, and its pursuer steers (Pursuit). The lookup reads the remembered position only, never the player.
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
  cohort table (`capacity.actors` entries). A pursuer leaves its cohort, and drops its route, when it gives up or takes another target (the want carries the
  target's generational handle); every cohort ends with its build, whether the build is placed, discarded or finds
  no goal, whatever goals its members have by then. On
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
  voxel horizontally, corners included, and floors from the class's height plus its step plus one voxel below it, to
  its drop limit plus two above it: a drop's source rests up to the limit plus one above the support it lands on, in
  the chunk layer over the support's own, so the edit's own layer is never the whole of what reads it
  (`nav/routes.rs#edit_region`; review 62, finding 3). Every place that box touches has its graphs marked stale,
  across faces, edges and corners and across chunk layers.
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
  players are not pushed. The content's `separation_m` is the least distance the pack keeps; the push is felt over half
  as far again (`PUSH_REACH`, a code constant), falling linearly from a whole to nothing there, so a third strong at
  the minimum; `separation_weight` is what a wish going on at full speed meets it with, and settles a pair at the
  minimum at a weight of three, nearer below it and farther above it. A pursuer going forward is slowed to a stand by the push and never sent back; sidestepping is free. The grid and
  its bucket table are sized from `capacity.actors`; the counter is `separation_candidates`, cumulative reads.
- **Squeeze at a narrow passage** (4b; the owner, drive-calls/pack-door, door = squeeze). Why: at PLAN's two-voxel
  door a 0.7 m body passes only on a lane of centres 0.3 m wide, so the pack must go single file, and the push holds
  it from doing so. The bounded attempt found the cause (STATE.md, Evidence, squeeze): a force balance, two members
  flush to the wall's face on either side of the lane, each wishing toward the lane and so toward the other, each
  pushed away by more than its wish. Spacing therefore gives way where, and only where, the pack is congested at a
  passage too narrow for two abreast:
  - **A narrow cell** is a cell of the class's graph with no diagonal out-edge and at least one straight out-edge
    missing (`nav.rs#DIRECTIONS`, the first `STRAIGHT` straight and the rest diagonal; the cell's out-edge mask,
    `nav/graph.rs#Cell`). A diagonal is admitted only where the cell's two straight edges round it are and the box
    sweeps across the square between them (`nav/graph.rs#transition`), so a cell has one exactly where it stands in
    a square of the lattice the box crosses: where the way is two lanes wide. A cell with none is in a passage one
    lane wide, whichever way it runs: a straight door's lane (no edge across), and a lane that runs diagonally to the
    lattice as a zigzag, whose cells each keep one straight exit on each axis but no diagonal (a flat strip of clear
    columns with -1 <= x - z <= 2, anchors at x - z = 0 and 1), which a test of "no straight edge either way along an
    axis" would miss. A two-voxel door's cells whose footprint takes a column of the wall are narrow (two through a
    wall one voxel thick, three through the course's two); the cell before the lane's mouth is not, nor a three-voxel
    door's two lanes, open ground, a room's corner or a wall's face. The missing straight is what tells a passage
    from a stepped basin: a cell whose four straight neighbours each rise a layer and whose four diagonal ones rise
    two keeps every straight exit and loses every diagonal to the lift (`nav/graph.rs#transition`, one lift per
    sample), so with no diagonal alone it would read narrow on open, uneven ground. With the clause it does not, and
    nor does a cell that loses only some diagonals to height. What it misses is a cell where two one-lane passages
    cross, which keeps all four straights: its neighbours along either passage are narrow, so a pursuer bound
    through the crossing still gives way within `squeeze_cells` of it. A ledge one lane wide between drops past the
    limit is narrow, as a pack on it can only go single file. It is read from the mask, a few bit operations, with
    nothing stored.
  - **Congested.** On a tick, a pursuer is congested when (1) its route, read at its own cell and followed by the same
    descent its heading takes (each step to the neighbour minimising edge cost plus field cost, ties by direction
    order), has a narrow cell among its own cell and the next `squeeze_cells` cells of the route (its kind's); and
    (2) the pack pushes it, the push of the tick's crowd on it being other than nothing. (1) reads the route's field,
    the graph and the pursuer's position; (2) reads the crowd's places, gathered by actor id before any mob steps
    (`sim.rs#gather_pack`); so whether a pursuer is congested follows from the tick, the ids, the positions, the
    route state and the graph alone (D-276Z5EFVMZJ73CIW). A pursuer with no route this tick (no heading read, a lost
    or arrived heading, a target in reach) is never congested.
  - **What separation does.** A congested pursuer moves by its wish alone: its push is read, so its reads count as
    every pursuer's do, and dropped. A pursuer that is not congested is pushed as before, by every one within reach,
    congested or not. So the pack queues at the door with no tie rule: those not yet bound for the passage are held
    back by those that are, and those that are go on, stacked if need be, as the unpushed control does, which arrives
    well within the bound.
  - **Where it reaches.** In graph steps, a pursuer gives way only in a cell at most `squeeze_cells` route steps
    before a narrow cell, and never past the passage's last narrow cell. In metres, along each horizontal axis: a
    step, straight or diagonal, moves an anchor at most one voxel (0.5 m) along each axis, and the lookup picks
    one of the four corners of the column the centre is in, not always the nearest (`nav/graph.rs#columns_near`,
    `nav/routes.rs#find_cell`), so at most 0.5 m from the centre along each axis; a pursuer gives way only with its
    centre within (`squeeze_cells` + 1) × 0.5 m of a narrow cell's anchor along each axis, 1.5 m for zombie_1's 2
    and 2.0 m for the sweep's widest, 3. The criterion's door zone is a box set by hand from the walls to hold that
    per-axis reach for every setting the sweep tries and the queue the attempt observed (STATE.md, Next); it is
    chosen for the mechanism, not independent of it, and what keeps the course from grading the squeeze by its own
    notion is that the zone is fixed in metres before the run and every push actually dropped is checked against
    it, at the place the pursuer stood when its push was read.
  - **Recovery.** None to run: congestion is decided afresh each tick from where the pursuer stands. Once its route
    no longer reaches a narrow cell within `squeeze_cells` (it has left the passage's last narrow cell), it is pushed
    in full that tick, by those still in the passage behind it too, which pushes it on and aside, never back from
    where it goes. No ramp: a ramp is history and another setting, and the bounded attempt showed that settings
    over history make the outcome chaotic (its one pass an island among failing neighbours).
  - **State.** Two tick stamps a pursuer in `nav/routes.rs#Pursuer`. One, the tick its heading last found a narrow
    cell within its kind's `squeeze_cells`: written by `Routes::heading`, read by `Routes::separated` in the same tick
    (a mob's heading is read before its push, `sim.rs#step_mob`), stale on any tick its heading was not read. The
    other, the tick `separated` last dropped a push that was not nothing, which with the crowd's place of the tick
    (`Crowd`'s `places`, where the pursuer stood when its push was read, kept until the next tick's gathering) is
    what the course observes of an actual give-way. The pursuers' table is made at freeze from `capacity.actors`
    and counted by `Plan::bytes` through `size_of::<Pursuer>()`, so both are sized and accounted with no new slab
    (D-PSG42SGCEEZ762OS).
  - **Content and code.** Content, in the kind's `navigation` entry: `squeeze_cells`, how far ahead along its route
    a pursuer gives way, in cells (required, no default); the existing `separation_m`, `separation_weight` and
    `separation_candidates`. Code: what a narrow cell is (a property of the lattice and the graph, not a choice a
    modder makes), and the most cells content may ask (`MAX_SQUEEZE_CELLS` beside `MAX_SEPARATION_CANDIDATES`, a
    limit of the mechanism that bounds the look-ahead's cost), checked at load.
  - **Cost.** Separation's reads are unchanged: at most pursuers × candidates a tick, a congested pursuer reading as
    any other. The look-ahead adds, to each navigating pursuer's heading, at most `squeeze_cells` more descents of
    eight neighbours each, the read a heading already makes, so at most pursuers × (1 + `MAX_SQUEEZE_CELLS`) × 8
    neighbour reads a tick, which needs no budget, as a heading's read needs none. A narrow test is a mask read. The
    counter `separation_spared` counts congested pursuer-ticks, beside `separation_candidates`, so a squeeze in play
    shows in the stats and the world scenario.

### Hearing (1d)
The owner's ruling adds that a pursuer "will listen (and in future: use other senses like smell) to re-acquire",
and that a wandering zombie that hears a player starts hunting them (drive-calls/2026-12-16-flow-1b, wander-hears =
yes-now). This is the least hearing that makes both playable: a player who walks away out of sight is followed by
their noise; one who stops and hides is lost when the hunt gives up; a player who walks, lands or builds near a
wandering zombie wakes it, so the night is louder. It is the sim half of B-YWMVIYMZH6UXAEKA (hearing is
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
- **Sight beats hearing.** A mob that sees a player this tick takes its target and goal from sight, as today. Only a
  mob that sees no player reads the noises.
- **A hunting mob re-acquires.** A mob that holds a target, seen or remembered, takes a noise only from its target,
  matched by the target's generational handle: the noise's place becomes its remembered place, and the hunt's count
  of ticks without news restarts. It then routes there as to any remembered place. A noise from any other player,
  nearer or louder, neither changes its target nor refreshes its memory. Why it stays so with wandering mobs woken:
  a pursuer that switches to whoever is loudest is pulled back and forth between two players and reaches neither, and
  its memory runs at most `give_up_s` before it wanders and hears anyone again.
- **A wandering mob is woken.** A mob of a hearing kind that holds no target takes, among the tick's noises whose
  place is within the noise's radius × its `range_scale`, the one whose place is nearest it, ties broken by the lower
  actor id of the source. It starts hunting that player: its target is the source's generational handle, its
  remembered place is the noise's place, and its count of ticks without news starts at zero. The noise's place is
  where the player was on the tick they made it, and the remembered place stays there as the player moves on; it is
  never the player's position at a later tick (the owner's ruling). From then on it is a hunting mob like any other:
  sight or its target's noise renews it, and it gives up at `give_up_s`.
- **A heard place is not a route.** Hearing moves the remembered place and restarts the count; it does not shorten
  a first route over graphs not built yet, which outlasts the memory (1c). So hearing is proven where a route can
  exist, staged or over built graphs, and pursuit from cold terrain stays a follow-up (B-4OPG7C7TW2V3CIVT) whose
  levers, memory and budget, are the owner's.
- **Cost.** A hunting mob: one scan of the noise table (at most the seats, eight) for its target's handle, and one
  distance test if that player made a noise. A wandering mob of a hearing kind: one distance test per noise of the
  tick, at most the seats (eight), so 512 live mobs cost at most 4,096 tests. The counters count noises made and
  heard (successful hearings), not tests. Noises follow from inputs and the choice from positions and ids, so
  the code joins the determinism guard.

### Stair blocks
Transferred to B-M2JZ2DIJE4SPQOWB, stair blocks' own slice with ramps (the owner,
drive-calls/2026-12-17-stair-blocks, defer). Flow builds none of this; the section stays as that slice's starting
design, and its "3c" is that slice's last step.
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
  - cells per place: 256 columns × the class's levels (4 for 1.8 m), held by the four-floors fixture;
  - a graph: those cells at a fixed size each (rest height, edge mask, each edge's target layer and chunk-layer
    offset), edges included;
  - fields: `F` complete fields over the cells of one field box, and one build slab per class;
  - the build's queue: two links a cell (8 B) over the box's cells, a cell queued at most once at a time, in a ring of
    buckets one more than the class's largest edge cost, every product and sum checked at load, and the longest
    route's cost bound taken over the cells of a column;
  - the wanted goals and the build's cohort: `capacity.actors` entries each;
  - the noise table (1d): one slot per seat;
  - regions, carried to horde's slice 5: per place, a label per cell, a region count and a boundary list with each
    region's start, all bounded by the cells a place holds (6,148 B a place for zombie_1); portals are the cells'
    own edges, with no table (horde PLAN.md, section 5, "Carried from flow", for the why);
  - the separation grid: `capacity.actors` entries and a fixed bucket table.
- The footprint is 1a's (zombie_1 as the one class, a 5 × 5 × 5 box, 1,000 places): graph 10,520 B a place (10.5 MB),
  512,000 B a field (4.1 MB for `F` = 8), the build's queue and cursor 1.5 MB: about 16 MB a class. Measured at freeze
  (Risks, Footprint).
- Nothing grows: a world past a bound is a mechanism limit refused at load, never a resize. A saturated legal fixture
  (columns holding their most cells, every field slot full, the most classes) builds every
  graph and field in the slabs. `server/tests/allocation.rs` holds steady ticks with a pack pursuing and edits landing to zero allocations.

### Where it runs in the tick, and its cost
- `Sim::run_tick` (`server/src/sim.rs`): operator requests, joins, asks, residency, the players' steps and builds, then
  **navigation**: invalidation from the tick's edits and holds, stale graphs rebuilt, the wanted goals gathered from
  the goals the mobs took last tick, completed builds taken into their slots, then the builds' share of work; then
  `step_mobs`, where each pursuer perceives (sight, then the tick's noises), sets its goal, reads its route and the
  separation grid made from the positions as mob stepping begins. A goal set in a tick is wanted from the next, so
  nothing in navigation waits on mob stepping. Players before mobs keeps D-BN5TKHGKJBAZO7PI; the new tick code joins
  the determinism guard (D-F7KKKDRXO7MCKKZR).
- **Budgets.** One count of work units a tick covers graph builds (a column scan or edge test), field builds (a
  predecessor direction examined) and, from 4a, region traversal; stale rebuilds come first and defer the build. Separation has its own bound, mobs × the
  content's candidates. A pursuer's read is a cell lookup and eight comparisons and needs no budget.
- **Cost.** The tick has 8 ms p99. A predecessor direction examined while a field settles a cell is a unit;
  a graph's column scan or edge test (the quarter-voxel sweep of a 0.7 m box) is dearer by a ratio measured at about
  36 over held chunks, in the test profile, by `nav::tests::price` (it measured about a hundred over terrain
  generated on each query, which production does not do), so it is priced at `GRAPH_UNIT` = 64 units: a tuning
  weight, set above the measured ratio, that aims a tick's budget at the time it is meant to take and is no bound on
  either kind of step. The hunt128 diagnostic shows the whole stage costing about 490 ns a unit, so 12000 units are
  about 5.5 ms there, not 1.5. 1b's first run priced every
  step a unit and one hunter's ticks ran from 5 to 13 ms, in stages whose timing (in a throwaway local build) put
  them in graph stepping; the scenario-world run now reports the navigation stage's CPU a tick and the work units
  of graphs and fields apart. A step is paid for in full before it runs, across ticks where the budget is short of
  one, so a tick never spends more than `nav_work_per_tick`. The default `nav_work_per_tick` is a target of about a
  millisecond and a half, not a guarantee: at three the horde phases' p99 rose past what they had. A first field
  over ungenerated graphs takes some hundreds of ticks (about 430 for one hunter's box, 390 to the first route on the
  demo-doorway course), longer than a zombie remembers (150), the pursuer steering straight meanwhile as it does
  without a route; the course that shows navigation therefore keeps the player in sight until the route is adopted.
  The lever for that latency is the cost of an edge test, not the budget or the memory.
- **Counters** in the server's stats: work units spent, graphs built, builds completed and restarted, field slots in
  use, wanted goals, routes adopted from a cohort, routes released by a saturated pool, the oldest route's age, separation candidates read, pursuers spared the push at a narrow passage, pursuits without a route, and
  from 1d noises made, noises heard, targets re-acquired by hearing and wandering mobs woken by hearing.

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
  everywhere; both are the owner's, and corner anchors need neither. A narrower body, as a pill or a box, and
  navigation's clearance alone are weighed in Body for doorways below.
- Variable off-centre anchors: the anchor is the column's centre where the box fits there, else the first of a fixed
  list of quarter-voxel offsets that fits. It routes every place the box fits, at the price of 16 cells a column (a
  staggered-support fixture of supports just left and right of a column gives six clear rests to a shifted box, and
  an offset byte), about four times the memory of corner anchors (69 MB a class against 16), a collider query a
  candidate offset, and a lookup by nearest anchor. Not built: the corner lattice reaches every place the box
  stands (the standing-completeness test), so this is the fallback if a proof finds a route that only an offset admits.
- Hearing over the region graph now: D-ZCXI4AUT53R6AEKI's attenuation needs regions (slice 5's) and tuning beyond the rung;
  a straight-line radius is the least that re-acquires, and the rule it is read through is the one later replaced.
- A wandering mob ignoring noises: the owner chose that noise wakes it (wander-hears = yes-now).
- A hunting mob turned to another player by a nearer or louder noise: it would be pulled between two players and
  reach neither; it hears others again once its memory runs out.
- A woken mob's remembered place at the player's position, or following them: knowledge it never perceived.
- Hierarchical field tiles (portal costs, then per-chunk tiles on demand): less work at 256 pursuers, more machinery now; slice 5's regions are what it would build on if slice 5's counters ask.
- Graphs built for every chunk as it is held: pays on every chunk crossing for chunks no route uses.
- A navmesh of polygons: every voxel edit re-cuts polygons, where cells follow the grid.
- Body classes by rounded boxes: a rounded box admits moves the real one cannot.
- Standability judged per voxel: a 0.7 m box spans three treads; only movement's box answers it.
- Neighbour by field value alone: ignores the cost of entering it.
- A field rebuilt whole in one tick: a full box costs milliseconds at once; a work budget spreads it deterministically.
- A build retargeted as the player moves: it may never complete.
- Pairwise separation, or every neighbour in a bucket: quadratic when a pack shares a bucket.
- Boids' alignment and cohesion, or hard collision between actors: not asked, and call 9 rules out the second.
- Congestion as stalled progress (the bounded attempt's (b): the push scaled down while a pursuer makes less than a
  share of its wished move, back as it moves): it frees the jammed pack, but it gives way wherever a pursuer is held,
  at a wall or round the player as much as at a door, against the owner's "only at the door"; it is history kept a
  pursuer and two settings whose one passing pair is an island; and a test can tell its ticks only by recomputing that
  history, grading the code by its own notion. A narrow cell is a property of the world as the body meets it (the
  graph is movement's box over the solids), so the test finds the same place by hand from the walls, and it holds
  no history.
- A queue, the one ahead on the route going first (the attempt's (c): a pursuer pushed only by those not behind it
  by the route's cost): mirrored places about a lane share a cost, a tie by actor id lets a jammed leader hold the
  rest (1 of 8 arrived), and the push becomes one-way everywhere, on open ground too, where the owner kept spacing.
  The squeeze queues the pack at the door by place instead: those bound for the passage push those that are not and
  are not pushed back, with no order to break ties in. A single-file queue through the lane with centres the
  minimum apart is geometrically possible (the lane limits who stands abreast, not how far apart in file), and the
  attempt saw one pass under the old criterion, an island among failing neighbours; no robust setting tried passed,
  and a queue that does needs an order into the lane that does not jam its leader, which is a design of its own
  (the owner's sheet, option `queue`).
- A push scaled down, not dropped, while congested: another setting, and the door's ticks are not counted against the
  spacing, so a partial push buys nothing the criterion measures and slows the door, where the full push jams it.
- Narrow measured in metres against the kind's minimum (a lane narrower than `separation_m` across): the lattice
  resolves widths to a voxel, and for zombie_1, whose minimum is a voxel, one lane is exactly no room for two abreast
  at the minimum. A kind whose minimum is wider than a voxel would count lanes across up to its minimum (Risks).
- A per-voxel state channel for facing: none exists (slice/ramps designs one), and four ids need none.
- A taller `step_height` for stairs: D-4DJW22T654YXHX4K forbids it.
- Stairs drawn as models beside the terrain: a second draw path where the terrain is one paged draw (D-ZS43UVPNS5JBWJAV).
- Opaque stairs: the mesher would hide the neighbour's face behind the stair's open quarter.
- A new world-placement mechanism for the tracer's demo: generated buildings already give walls and doorways.

### Body for doorways
The owner asked (drive-calls/2026-12-16-flow-1b, tracer-length): "what if we'd compute collision based on a pill
that's small enough for 2 voxel wide doorways?" Weighed here against keeping the real body, with variable
off-centre anchors or fixed corner anchors. The owner ruled keep-real-body (drive-calls/2026-12-16-flow-body): the
real body with corner anchors, built in 1b; the rest is the weighing that led there.
- **The geometry.** A voxel is 0.5 m, so a generated door (`core/src/world/worldgen.rs#Building`) is 1.0 m wide, its
  column centres 0.25 m and 0.75 m from a jamb, its middle on the voxel boundary at 0.5 m. zombie_1's box is 0.7 m
  (`content/packs/mork.bestiary.ts`, radius 0.35) and fits with its centre in 0.35 to 0.65 m, which holds no column
  centre; the player's is 0.6 m (`content/packs/mork.body.ts`, radius 0.3).
- **(a) The width.** To stand at a column centre in the door, a body's half-width must be at most the 0.25 m to the
  nearer jamb (movement ignores a 1 mm contact, `core/src/movement.rs#SKIN`): at most 0.5 m wide. In a straight
  opening between parallel voxel faces, a vertical pill fits exactly where a box of its width fits; round corners
  change its clearance on diagonals and how it slides past an outside corner, which does not change a straight door.
  The 0.25 m to the nearer jamb is the same in a one-voxel gap, so any body
  that routes a two-voxel door at a column centre also routes every one-voxel gap, which neither zombie_1 nor a player
  passes today. Steering also needs a margin: at 0.5 m the body fits a one-voxel gap only within 1 mm of its centre, so
  a sim body would be about 0.4 m (radius 0.2: 5 cm either side in a one-voxel gap, 0.2 to 0.8 m in the door). Only
  the real 0.7 m box, anchored off column centres, routes the two-voxel door and leaves one-voxel gaps closed.
- **(b) As the sim's collider.**
  - Movement: mork collides only boxes. `Collider` is a radius and a height swept one axis at a time, stopping at
    the first voxel face; `walk` lifts by voxel layers, and `stand`, `overlaps_solid` and `jump_clears_step` read the
    same footprint. A pill is a new collider: a circle against voxel faces and corners, sliding round corners off-axis,
    a flat base kept so a step stays step_height (a rounded base climbs edges by geometry, against
    D-4DJW22T654YXHX4K), tested against the two-box stair blocks (B-M2JZ2DIJE4SPQOWB) and ramps' agreed ground query, and either every
    actor becomes one (the player's feel and prediction change) or `MorkHabitus` gains a shape across content and
    the C API. Its doorway effect is the same as a narrower box's, which needs no movement code: only the content's
    radius.
  - Crowd separation: unchanged. Actors do not collide (call 9), and zombie_1's separation minimum (0.5 m) already
    exceeds a 0.4 m body.
  - What players see and feel: a 0.4 m collider lets the zombie's centre come 0.15 m closer to a wall or jamb than
    today. The shambler's rig is loaded from its asset, not sized from the habitus (`core/src/actors/manifest.rs`, `core/src/actors/rigs.rs`), so
    whether and how far its mesh then clips into walls is for a play check, not a figure here. Zombies pass one-voxel
    gaps a player cannot, so a one-voxel hole a player leaves in a wall is a door for them.
  - Determinism: a narrower box keeps movement's arithmetic as it is; a pill adds a square root (correctly rounded,
    so deterministic) and new code under the guard.
  - 1a's tests: the proof is per class and reruns; `doorways_one_and_two_voxels_wide_have_no_cell_and_three_are_walked_through`
    and `movement_passes_a_gap_of_two_voxels_that_the_graph_has_no_cell_in` flip, one and two voxels gaining cells;
    the nav fixtures keep their own zombie habitus, so they change only where they are meant to model zombie_1.
- **(c) As navigation's clearance only**, the sim keeping the 0.7 m box: rejected, not an option. The graph puts a cell at the door's column
  centre, where the box overlaps the jamb by 0.1 m: entering, its slide stops at the jamb's face, and steering aimed at
  the next anchor has no sideways part to free it. A steering rule that shifts toward the opening's free middle when
  blocked would be an unproven heuristic, and it is off-centre anchors computed late. Worse, every one-voxel gap gets
  cells the box never passes: the field leads pursuers into them, and they stand there until `give_up_s`, every time,
  which no steering recovers. It breaks 1a's proof (every admitted edge walked by `movement::step`) and the rule
  that the graph misses routes but never invents them.
- **Corner anchors** (the real body, the review's proposal, checked against 1a's `server/src/nav`):
  - *The lattice.* A cell's anchor is its column's low corner, a voxel corner, instead of its centre. Centred there,
    the 0.7 m box spans [-0.35, 0.35] m about the corner, which `Collider::layers` reads as two columns per axis: a
    fixed 2×2-column footprint at every anchor, where a column centre gives 3×3. A class takes the lattice that gives
    its box the fewer columns (corners for a box over one voxel and at most two wide, as zombie_1's 0.7 m, the
    player-sized 0.6 m and the 1.0 m gorehorn; centres for one at most a voxel wide, or over two and at most three),
    decided at load from the box, so a graph is the same on every run.
  - *Doorways.* A two-voxel opening's middle is a voxel boundary, so a lattice line runs down it in either
    orientation: the fixture of 1a's `doorways_one_and_two_voxels_wide_have_no_cell_and_three_are_walked_through`
    (gap z = 14 and 15) gets cells at z = 7.5 m, with the footprint in the gap's two columns. A one-voxel gap has none:
    each corner's footprint takes a jamb column. A three-voxel gap gets two lanes (z = 7.5 m and 8.0 m), not 1a's one.
  - *Standing, narrow ledges.* Wherever movement's box stands, its footprint is at least two columns on each axis and
    holds the column whose top it rests on; some 2×2 window inside it holds that column, and its corner is one of the
    four corners of the column the box's centre is in. That corner's box reads a subset of the voxels the real box
    reads, so it is clear and rests at the same height. A one-voxel ledge along a wall or a floor's edge is a case of
    this. So the lattice misses no place the body stands, and a pursuer's or a goal's cell is looked up among the four
    corners of its column, nearest first, then in a fixed order: the lookup is total for a standing pursuer. A goal
    place where no zombie box stands (a player's 0.6 m body fits where the zombie's does not) keeps today's rule: the
    nearest cell below within the drop limit, else no goal and the pursuer steers.
  - *Bound and memory.* Every anchor's box has the one fixed footprint, so its rests are a support and the box's
    clearance apart: 1a's `BodyClass::levels` holds, 4 a column for 1.8 m, with no offset byte; the staggered-support
    case that forced 16 needs two footprints and cannot arise. The footprint is 1a's about 16 MB a class (about
    10.5 MB of graphs at 256 × 4 cells of 10 B a place over 1,000 places, 4.1 MB of fields at `F` = 8, the build's
    1.5 MB), against variable offsets' about 69 MB.
  - *Stairs.* Whole-block staircases: the 2×2 footprint spans two treads where the centred box spanned three, and
    each sample lifts at most one layer, within step_height; a staircase two voxels wide gains a lane, which 1a's
    centred box had none of. Stair blocks' half-layer rests reopen the anchor rule in B-M2JZ2DIJE4SPQOWB, whichever lattice.
  - *Chunk crossings.* A corner on a chunk's low face is that chunk's column 0's anchor, each corner owned by one
    column of one place. Its box reads one column into the lower neighbour, within the one column 1a's centred box
    already reached either side (`BodyClass::reach_columns`), so cross-face edges and residency's reach are unchanged.
  - *The proof.* 1a's sweeps run from anchor to anchor through movement's collider, so every admitted edge stays an
    edge `movement::step` walks; the change is the anchor function in `scan` and `transition` (`centre`). Fixtures
    re-baselined in 1b: the two-voxel doorway gains its lane (and
    `movement_passes_a_gap_of_two_voxels_that_the_graph_has_no_cell_in` becomes the walk through it), the three-voxel
    doorway's two lanes, the drop fixture's anchor (`a_drop_within_the_limit_is_walked_down_and_one_past_it_is_left_out`
    centres a box at x = 16), a two-voxel staircase added, and a standing-completeness test: on each fixture, every
    sampled place where movement's box stands has a cell at one of its column's four corners at that rest. No fixture
    is known to fail; a route that only a variable offset admits, if the proof finds one, is the case for keeping
    offsets.
- **(d) Cost**, by relative effort, the corner anchors as 1. Variable off-centre anchors: about twice that, with 16
  cells a column and about 69 MB a class. Corner anchors, the real body: the lattice choice, the four-corner lookup,
  the re-baselined fixtures and the completeness test; 4 cells a column; about 16 MB a class. A narrower box (0.4 m)
  as the sim's body: about half that (content, the two flipped tests, a play check of clipping); with a body at most
  a voxel wide a centred footprint is one column, so the same 4 cells a column and about 16 MB a class. A pill
  collider of 0.4 m: the narrower box's game effect and bounds, at several times the corner anchors' effort with its
  review, in movement code slice/ramps also changes.
- **Conclusion.** A pill buys nothing over a box of its width at a straight voxel doorway; the width decides, and any
  width that stands at a door's column centre opens every one-voxel gap. Corner anchors keep the real body, one-voxel
  gaps closed and 1a's bound and memory, for a little more than narrowing; the owner chose the real body.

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
  it to a heard noise (the owner, drive-calls/2026-12-16-flow-1b, memory-clock = from-perception: counting from
  arrival would keep a zombie with no route searching without end). The courses are laid within it, and the value
  is tuned in play.
- **A lattice may miss a route.** The corner lattice has a cell at every place the box stands on the fixtures
  (the standing-completeness test), but a lane it does not make is a route lost. The fallback is variable
  off-centre anchors (Alternatives), taken up if a proof finds a route only an offset admits.
- **Slice/ramps** changes movement's ground; its activation verifies navigation over its ground query. The shared
  geometry contract and quad encoding went with stair blocks to B-M2JZ2DIJE4SPQOWB.
- **The squeeze's reach.** A narrow cell is one lane at the lattice's resolution, a voxel: right for a kind whose
  `separation_m` is at most a voxel (zombie_1's is one), short for a wider one, which would still jam a door two
  lanes wide; such a kind needs lanes counted across up to its minimum, built when one exists. A cell at the held
  box's edge reads unheld voxels as solid and may look narrow, giving way to a pursuer at the edge of what is held,
  where no door is: harmless, as it only drops a push. A one-lane corridor or staircase is narrow along its length,
  so a pack goes single file all through it, as it must. Height can still make a cell narrow where a body could
  pass two abreast only by stepping, as on a cell with no diagonal for its lift and one straight neighbour past the
  step: rare terrain, and the cost is a push dropped, never a route changed; the proof fixtures list which of their
  cells read narrow.
- **Footprint.** Corner anchors keep 1a's 4 cells a column and about 16 MB a class (Sizing), most of it graphs for
  every resident place. The figure at freeze decides among the remedies, each its own proof: fewer graph slots than
  places recycled by use, or a narrower cost type.
