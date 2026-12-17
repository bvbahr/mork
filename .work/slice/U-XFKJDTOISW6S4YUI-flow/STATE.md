---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - 'Stair blocks: a stair block from content holds two quarter-metre steps in one 0.5 m block, its facing set where it is placed; movement collides with it as two boxes, its mesh shows two steps, and a player walks a staircase of four stair blocks up and down with their own prediction corrected on none of the walk''s ticks (prediction''s module test, the server stepping the same inputs), and does so on the demo; outside test fixtures, content validation refuses a stair until movement, drawing, prediction and navigation are proven over stair blocks together'
  - 'Control: on every course below, a steering-only pursuer is not within its reach of the player by the course''s bound; it stalls at the wall or gives up. It has zombie_1''s habitus, sight and hunt and the same knowledge of the target as the navigator, and differs from it only in lacking the navigation entry'
  - 'Courses: a navigating pursuer with zombie_1''s habitus, sight and hunt, which saw a lit player before the player went out of sight, routes only to where it last saw or heard them and arrives within its reach of the player within 1.5 × L / walk_speed + 2 s of the tick the player left its sight. L is the course''s shortest walkable route, measured by hand in the test and not read from navigation; each course states the player''s last-seen place, where steering stalls, and where the pursuer regains sight before hunt.give_up_s runs out. The courses are: around a wall across a chunk boundary through a generated building''s two-voxel doorway; up a staircase of whole-block steps and down one; up a staircase of stair blocks and down one'
  - 'Hearing: a player''s walking at or above the content''s speed, landing and building make noises of the radii their kind''s content gives; the speed suppresses footsteps only, so a player standing still makes no footsteps but still makes a landing''s or a build''s noise. A hunting mob that sees no player takes a noise only from its own target, by generational handle, within radius × its range_scale, as its remembered place, restarting its memory; another player''s noise, nearer or not, neither redirects nor refreshes it. A wandering mob that sees no player and hears one or more noises within radius × its range_scale starts hunting the nearest noise''s player (ties by the lower actor id), its remembered place that noise''s place, never the player''s later unperceived position, and each later noise of that player it hears renews it as a hunter''s; one beyond radius × range_scale by 1 cm keeps wandering, and a woken navigator arrives at the last heard noise''s place within 1.5 × L_n / walk_speed + 2 s of the last heard tick, L_n measured by hand, and forgets at give_up_s after it within a tick. On the hearing course the player stops beyond reach of the last-seen place and out of sight of it and of every route to it; while unseen, the pursuer''s remembered place moves to the heard places and its count restarts, and it reaches the player within 1.5 × L_h / walk_speed + 2 s of the first heard tick, where the same navigator without hearing does not and forgets at give_up_s within a tick, as does a hearing one when the player stops without moving on. Noises are server-only, in no datagram and no save'
  - 'Replanning: an edit that closes the route a pursuer is on, mid-pursuit, is replanned through the region graph''s portals, and the pursuer arrives within the same bound measured from the edit over the new route'
  - 'Separation: in a pack of eight pursuing one player over the wall course, every member arrives within the course''s bound. Over the window from the course''s start tick to the last arrival, for each pair, over the ticks both pursue, the two centres are closer than the content''s minimum (0.5 m for zombie_1) on at most 10 % of those ticks. This is by soft separation in steering, with no hard collision between actors (call 9)'
  - 'Data: the walkability graph, its regions and portals, and the flow fields, keyed by remembered goal places and shared by the pursuers of one goal from a bounded pool per class, are derived and server-only (in no datagram and no save). They are sized at freeze from one sizing description, which both allocation and accounting use, with the worst case stated for cells, edges, portals, the queue, and all complete slots and the build slab per class. A saturated legal fixture fits that size, and they allocate nothing across steady ticks with a pack pursuing and edits landing, held by the counting-allocator test; an edge carries a kind and a cost, and ground is read through movement''s shapes, so a costed bash edge (D-3SOHCVQ423MB7P2D) and corpse ground (B-RMV4ODXLXYLFTNGH) are additions, not rework'
  - 'Cost: navigation''s work in a tick never exceeds the content''s budgets (module test). One budget covers graph builds, field relaxation and region traversal; separation has its own bound, mobs × candidates, even when the whole pack shares one bucket. The work is counted in the server''s stats, and the world scenario''s hunt phases on the reference machine report it beside tick CPU p99 with navigating hunters, against told''s steering-only baseline of the same phases'
  - 'Play: the clean and impaired demo servers run a course with a wall, a staircase of whole-block steps and one of stair blocks, zombie_1 navigating it, and the owner has played it'
---

# slice/flow

## Purpose
Milestone horde's slice 3, the frontier's navigation rung (criterion 2): a small pack of zombies finds its way to a
player around walls and up and down stairs, where steering alone stalls. It is the first rung where a horde chases
rather than gathers, so it is played as soon as the first pursuer paths.

## Scope
In:
- navigation's three layers but bashing (D-ZCXI4AUT53R6AEKI): a walkability graph per held chunk and body class with
  regions and portals and corner anchors, a flow field per remembered goal place and body class from a bounded
  pool, local steering with soft separation;
- the kind's optional `navigation` entry that selects it (D-SAINYWY2CZTTDPCV), zombie_1 taking it;
- the hunt's knowledge of a player it has lost from sight: where it last saw or heard them, never where an unseen
  player is (the owner, drive-calls/2026-12-16-flow, unseen-pursuit = last-seen), the same for every hunting kind;
- a minimal hearing (1d): noises from players' walking, landing and building within a straight-line radius, from
  content, taken by a hunting mob only from the target it holds, and by a wandering mob from the nearest player it
  hears, which it then hunts (the owner, drive-calls/2026-12-16-flow-1b, wander-hears = yes-now);
- stair blocks (B-H2OKIPFGUELPROWL, call 6): content, shape and facing, two-box collision in movement for every
  actor and in prediction, the mesh's two steps, gated in content until all of these and navigation hold;
- replanning on edits and on residency's reuse of places, whatever made them;
- the demo course from generated buildings, the client manual, the measured runs below.

Out:
- ladders and the climb mode: slice 4, which adds ladder edges per body class to this graph;
- bashing (D-3SOHCVQ423MB7P2D) and corpse ground (B-RMV4ODXLXYLFTNGH): survival-loop; the graph only leaves room;
- the 256-pursuer tick gate with an edit burst (P256), and pursuit beyond the held chunks: slice 5;
- hard collision between actors (call 9);
- players placing stair blocks (the owner, drive-calls/2026-12-16-flow, player-stairs = content-only; building work
  later);
- sound attenuated over the region graph, a hunting mob turned to another player by sound, noises from mobs, sound
  played back to clients (B-YWMVIYMZH6UXAEKA), smell and other senses, smarter enemies (D-T5XZ24HUDQ6WR2KP);
- widening generated doors or narrowing zombie_1's body (the owner's, if ever).

## Context & constraints
- **Design:** DESIGN.md here; the milestone's DESIGN.md and PLAN.md section 3 hold the why of the slice's place.
- **Already true:** a hunting mob perceives, then steers straight at what it sees or walks to where it last saw it until
  `hunt.give_up_s` (`server/src/sim.rs#step_mob`, `server/src/mobs.rs#steer_towards`), and jumps only a ledge its jump
  clears (D-ZJUQEWFEX5COOMCE). Movement's solids are whole voxels (`core/src/movement.rs#Solids`). Every world edit,
  a player's build or the desk's, goes through `server/src/sim.rs#edit`, which keeps the held chunks current
  (`server/src/residency.rs#edited`) and counts a revision. Nothing paths, and actors do not avoid each other.
- **Must stay true:**
  - the cornerstones: per-build determinism (D-276Z5EFVMZJ73CIW), static allocation sized from declared capacities
    (D-PSG42SGCEEZ762OS), mods change content and never code (D-KLDRXVXUNT5YLWRL), the authoritative server
    (D-B55FU43Y54ZJ5EEM);
  - navigation data derived and server-only, never sent or saved; clients never predict other actors
    (D-ZCXI4AUT53R6AEKI);
  - one movement for every actor (D-BN5TKHGKJBAZO7PI, D-PEN2IMC2LDAPWBO2); one block of rise walked, two a wall
    (D-4DJW22T654YXHX4K); zombie_1 climbs nothing (D-5QXBUJ72AO4XZ4JQ);
  - the determinism guard covers the new tick code (D-F7KKKDRXO7MCKKZR).
- **Beside it:** slice/ramps (milestone vehicles) changes movement's ground and the mesh's encoding too. The two
  agree one geometry contract and one quad encoding before either implements its part, and ramps' activation
  verifies navigation over its ground query (DESIGN.md, Stair blocks).
- **Budgets** (D-CBCY4M2MH23FPM7A, the reference machine): tick CPU p99 8 ms. Told's unchanged-sender baseline
  already breached it with 32 hunters (p99 13,951 µs, perception's floods, B-YHZKS4NJBEIHOW4T), so this slice
  reports navigation's own share by its counters beside the tick, and the tick gate at scale stays slice 5's.
- **Runs, named up front** (one serial queue on the reference machine): `mise run deploy U-XFKJDTOISW6S4YUI
  scenario-world` after step 1b and after step 4b. No frame run: stair blocks add a few quads where content places
  them, and the frame budget is not in question unless a run says otherwise.
- **Appetite**, by relative effort and no dates (the owner's preference): the slice is ten tasks (PLAN.md). The
  tracer, steps 1a to 1c, is about four 1a's: 1a one and its review's fix round a third; 1b about two, of which the
  corner anchors, their proof and the lookup are about a third, and goal-keyed slots with cohorts and placing about
  a third over seat-keyed fields; 1c a third. Hearing, 1d, is about one 1a, after the tracer's play, of which waking
  a wandering mob is a third. Past either, the lead re-scopes rather than extends. The owner chose the real body
  with corner anchors (body-for-doorways = keep-real-body), the middle option of DESIGN.md's Body for doorways:
  narrowing zombie_1 was about half the anchors' effort and a pill collider several times it.

## Next
1b is built on the owner's ruling of the body (drive-calls/2026-12-16-flow-body, body-for-doorways =
keep-real-body): zombie_1 keeps its 0.7 m box and the anchors are voxel corners (DESIGN.md and PLAN.md revised; the
variable off-centre anchors are Alternatives' fallback, taken up only if a proof finds a route that only they admit).
What 1b still owes: the scenario-world run on the reference machine, the lead's review and the merge. Then 1c, the
tracer's demo, which the owner plays.
Hearing, to re-acquire and to wake, is 1d, after the tracer's play.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Step 1a, `server/src/nav` (module tests only, `cargo test -p mork-server --lib nav::`, 24 tests; the figures are
after astra's review round, which fixed the queue ring, the diagonal's lift, sizing's overflow checks and the proofs):
- Against movement (`nav/tests/proof.rs`), zombie_1's box and step from the compiled demo content, and a drop limit
  of 1.5 m that is a test constant (`nav/tests.rs`), not yet loaded from content. The window is 20 x 20 columns over
  two by two places and two chunk layers; every admitted edge of every cell is walked anchor to anchor by
  `movement::step` (an edge whose target place is not held fails the proof), and no straight edge to a cell of the
  target column, in any held chunk layer, by absolute height, is walked.
  - floor: 400 cells, 3200 edges admitted, all walked, none refused;
  - one-block rise: 3200 admitted, rises and drops both walked; two-block wall: 3140 admitted, 20 refused, none climbed;
  - doorways 1, 2 and 3 voxels wide: 2960, 2946, 2936 admitted (40, 46, 44 refused); no cell on the floor in a gap of
    one or two, and one in the middle of a gap of three;
  - pillar 3128 admitted, 12 refused; inside corner 2934, 42 (corners are cut only where the box clears them);
  - whole-block staircases, up and down: 1 wide 3108 (17 refused), 3 wide 3096 (19), 3 wide with two-voxel treads 3048
    (29); a turning staircase 3033 (30);
  - drops of two and three blocks (the 1.5 m limit): 3140 admitted, 60 drops, no rise; four blocks: 3080 admitted,
    no drop, the cell at x = 16 resting on the platform's edge (rest 8) has no edge to x = 17 (rest 4), and none
    comes back up;
  - a rise and a drop of a layer across a chunk face and a chunk layer at once (rest 15 of one place to rest 0 of the
    place over and next to it, and back): 3200 admitted, 60 rises, 60 drops, each walked;
  - a corner with a block at one side and a stack of two at the other: both straight edges are admitted, the diagonal
    that would lift twice in one sample is not (9 refused, each not walked).
- Fields (`nav/tests/fields.rs`): a drop is followed down and never offered up, and past the limit neither way; the
  cheaper route wins where the shorter costs more (280 against 160 with the ridge's rise and drop costs 100 and 30);
  a straight step dearer than a diagonal one (30 against 10) is settled in order, against distances worked by hand,
  and the same over budget splits; the field is the same over two builds and over budget splits of u32::MAX, 1, 7
  and 500. A goal that changes on every tick, one work unit a tick, over one place: six builds complete, each in
  more than a thousand ticks, each field's goal is the one its build started with, and its costs equal an
  independent whole build's for that goal (no stale slab). Which goal the pursuit starts a build on is 1b's.
- Sizing (`nav/tests/sizing.rs`): a fixture with four floors in a column (the most cells a column holds) builds every
  graph, and four fields reach each cell once, in the slabs `NavSizing` counted. Eight distinct classes, each with
  saturated graphs, its build slab and all four field slots complete at once: the summed allocated bytes equal
  `NavSizing::bytes()`, class by class and together. A world past a bound (nine classes, a drop limit or step of a
  chunk, costs that could overflow, a straight or diagonal step of nothing, no fields or an empty box) is refused at
  load; so is arithmetic that overflows (a box of exactly 2^64 places, places past an i32, cells past a u32, graph
  bytes, field bytes and their sum), before anything is made; a field is not started for a box or goal it was not
  sized for, nor for a box whose places overflow.
- Footprint at the demo's defaults (zombie_1 as the one class, 8 players, field box 5 x 5 x 5 places, 1000 places
  resident): graph 10,520 B a place (10.5 MB in all); a field 512,000 B (4.1 MB for 8); the build's queue and cursor
  1,536,104 B; 16.2 MB together.

Step 1b, corner anchors (the graph proof's window and fixtures as 1a's; `cargo nextest run -p mork-server --lib
nav::tests::proof`, 11 tests; this supersedes the centre-anchor figures above wherever they differ):
- A box of 0.7 m takes the corner lattice (`BodyClass::lattice`), and every admitted edge is walked by `movement::step`
  from anchor to anchor on every fixture: floor 3200 admitted; doorways 1, 2 and 3 wide 2960, 2948 and 2960 admitted
  (40, 42, 40 refused); pillar 3152 (8); inside corner 2952 (40); staircases 1 wide 3124, 2 wide 3118 and, with
  two-voxel treads, 3070, 3 wide 3112 and 3064; the turning staircase 3052; the drop fixtures as before; the chunk
  face and layer fixture 3200, 60 rises and 60 drops; the corner that would lift twice 3178 (6 refused). Nothing
  found a route only a variable offset admits.
- Doorways: a gap of one voxel has no cell on the floor at the wall's two columns, a gap of two one lane (z column 15)
  and a gap of three two (15 and 16), none beside them; the graph walks east through the gap of two from x = 14 to 16,
  and movement walks it.
- Standing completeness: on a floor, a rise, a pillar, an inside corner, doorways of one, two and three and a
  staircase two wide, every place sampled on an eighth of a metre (voxels 8 to 24, rests 4 to 11) where movement's
  box stands, 3493 to 4096 places a fixture, has a cell at that rest at one of the four corners of its column.
- Pursuit on the Arena (`server/src/sim/pursuit.rs`, 20 tests): navigator against steerer on a wall course with a
  doorway three and two voxels wide, each the same ticks twice with the arrival required; last-seen place and
  forgetting; shared and distinct fields; cohort adoption; a moving player (each completed build adopted in its tick,
  the mob closing on the player between adoptions); one slot with two goals (the holder alternates at least four
  times, each hand-over a counted release); a goal outside the held places; place reuse; an edit above a built cell on
  the layer under a chunk boundary (its graph and the layer's rebuilt, the field rebuilt); and the review's policy
  cases: a target switch during a build and with a route held, an edit ending a build while another pursuer's goal
  has moved and a third waits, goals all changing at once with the wanted table nearly full, and a dirty sole slot
  rebuilt for its follower before the goal it moved to.
- Allocation (`server/tests/allocation.rs`): the crowd window asserts a field complete before it and a route held
  across it (the crowd's slots in use, the oldest route's age growing); the hunt lifecycle window, round the corner
  wall, holds a navigating hunter beside the non-navigating one and asserts that its fields were started, completed
  and adopted inside the window. The sim and generation threads allocate nothing across both. The world scenario's
  hunt and horde phases spawn the navigating kind and report `nav.work_per_tick`, fields built, routes taken and
  released, mob-ticks steered without a route and the oldest route; the reference run is owed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: navigation's shape: graphs per held chunk and body class built on demand from movement's own box, directed edges, regions and portals, cell fields per remembered goal place and class, shared by the pursuers of one goal from a bounded pool of slots per class, built backwards from a goal snapshot in a build slab under a per-tick work budget and adopted by the build's cohort (DESIGN.md)
- [ ] decision: a stair block is four palette ids, one per facing, expanded at load; movement reads voxel shapes, not solidity (DESIGN.md)
- [ ] decision: the generated buildings' doors are two voxels wide (`core/src/world/worldgen.rs`), and movement walks them off-centre, but the graph's anchors are column centres where the 0.7 m box needs three clear columns, so 1a's graph had no cell in the door and no route through it (1a's soundness held: the graph misses routes, never invents them). The owner ruled the real body kept (body-for-doorways = keep-real-body), and 1b anchors a 0.7 m class's cells at voxel corners, so a two-voxel gap has a lane of cells, a one-voxel gap none, and every place the box stands has a cell at one of the four corners of its column (a test over eight fixtures): 4 cells a column, no stored offset. Variable off-centre anchors stay the fallback should a proof find a route only they admit
- [ ] learning: nav names no seat: `NavLimits.fields` sizes the per-class field pool, whose policy 1b sets
- [ ] learning: the bucket queue is an intrusive doubly linked list per cost bucket (next and prev per cell, 8 B), not the design's 8 entries a cell; a ring of `max_edge_cost + 1` buckets, where the dearest edge is the dearer of a straight and a diagonal step plus the dearer of a rise and a drop (zero steps are refused at load)
- [ ] learning: an edge stores the target's rest layer and chunk-layer offset (-1..=1), not a level index; a cell hangs over a ledge where its footprint rests on the highest support under the 3 x 3 columns
- [ ] learning: one build slab per class, not one shared, as classes' cell counts differ
- [ ] learning: `movement::Collider` is now public (and `SKIN`), so that whatever plans a move asks the box the step collides with
- [ ] perf: 1a done: graph builds and field relaxation are counted in work units (one per column scanned, per transition tested, per direction's predecessors read) and resume under any budget; the footprint at the demo defaults is measured above; nothing is timed. Not done: time per unit, the budget's setting from content, the allocation test (1b), regions.

## Log
- 2026-12-16 initialized
- 2026-12-16 purpose, scope, criteria, design and plan drafted for review
- 2026-12-16 review round 1 (fix first) taken: transitions from movement's box, directed fields, residency in the tracer, the pursuit question gating 1b, the stair gate, tighter courses, one sizing description, a shorter tracer
- 2026-12-16 phase initialize → execute
- 2026-12-16 step 1a done: the nav module proven against movement, fields and sizing tested; the two-voxel door has no cell (Harvest)
- 2026-12-16 1a review round 1 fixed: queue ring, diagonal lift, sizing overflow, cross-layer movement proof, moving-goal and saturation tests
- 2026-12-16 the owner answered drive-calls/2026-12-16-flow: player-stairs content-only; unseen-pursuit last-seen, with 'but it will listen (and in future: use other senses like smell) to re-acquire'
- 2026-12-16 planning pass for the rulings and 1a's review: fields keyed by remembered goal places from a bounded pool per class; off-centre anchors first in 1b (doorway, the lead's call); hearing to re-acquire as step 1d; a player's place of a stair refused; appetite re-estimated
- 2026-12-16 the owner answered drive-calls/2026-12-16-flow-1b: memory-clock from-perception; milestone-wording adopt; wander-hears yes-now (1d revised); tracer-length unanswered, asking instead about a pill body for two-voxel doorways (DESIGN.md, Body for doorways; two calls in Next)
- 2026-12-16 the plan review of the answers (fix first) taken: corner anchors weighed and recommended for the real body, the waking test measured from the last heard tick, the sheet's options carrying the tracer's appetite
- 2026-12-16 step 1a merged at cfcb0db3; the body sheet is drive-calls/2026-12-16-flow-body (the lead raised it after the fix round's verification approved)
- 2026-12-17 step 1b begun (all but anchors): the navigation content entry, capacity.nav_fields and nav_field_box, world.nav_work_per_tick, and the navigator and steerer test kinds
- 2026-12-17 the owner answered body-for-doorways = keep-real-body; corner anchors built in 1b (DESIGN.md and PLAN.md revised, the nav fixtures re-baselined, the standing-completeness test added); the owner prefers no time estimates, so appetite is relative effort
- 2026-12-17 the horde milestone's criterion 2 already carries the wording wanted for a pursuer that has heard a player (sight or hearing, "where it last saw or heard them"), so that owner call is applied and dropped from Next
- 2026-12-17 1b review round 1 (fix first) taken: the target's handle carried through the want (a mob that turns to another starts over), a build's cohort ending with the build whatever its members' goals, the wanted table compacted before new goals come in and a full table an invariant failure, a followed dirty slot scheduled by when it went dirty whatever its followers' goals; the allocation window's navigator, the pursuit tests' claims
- 2026-12-17 the owner answered drive-calls/2026-12-16-flow-body: body-for-doorways keep-real-body (corner anchors, now in 1b's scope); wording-woken as 'sensed a player ... where it last sensed them'; and no time estimates to the owner, relative effort between choices where it helps
