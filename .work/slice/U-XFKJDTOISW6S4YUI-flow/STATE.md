---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - 'Control: on every course below, a steering-only pursuer is not within its reach of the player by the course''s bound; it stalls at the wall or gives up. It has zombie_1''s habitus, sight and hunt and the same knowledge of the target as the navigator, and differs from it only in lacking the navigation entry'
  - 'Courses: a navigating pursuer with zombie_1''s habitus, sight and hunt, which saw a lit player before the player went out of sight, routes only to where it last saw or heard them and arrives within its reach of the player within 1.5 × L / walk_speed + 2 s of the tick the player left its sight. L is the course''s shortest walkable route, measured by hand in the test and not read from navigation; each course states the player''s last-seen place, where steering stalls, and where the pursuer regains sight before hunt.give_up_s runs out. The courses are: around a wall across a chunk boundary through a generated building''s two-voxel doorway; up a staircase of whole-block steps and down one'
  - 'Hearing: a player''s walking at or above the content''s speed, landing and building make noises of the radii their kind''s content gives; the speed suppresses footsteps only, so a player standing still makes no footsteps but still makes a landing''s or a build''s noise. A hunting mob that sees no player takes a noise only from its own target, by generational handle, within radius × its range_scale, as its remembered place, restarting its memory; another player''s noise, nearer or not, neither redirects nor refreshes it. A wandering mob that sees no player and hears one or more noises within radius × its range_scale starts hunting the nearest noise''s player (ties by the lower actor id), its remembered place that noise''s place, never the player''s later unperceived position, and each later noise of that player it hears renews it as a hunter''s; one beyond radius × range_scale by 1 cm keeps wandering, and a woken navigator arrives at the last heard noise''s place within 1.5 × L_n / walk_speed + 2 s of the last heard tick, L_n measured by hand, and forgets at give_up_s after it within a tick. On the hearing course the player stops beyond reach of the last-seen place and out of sight of it and of every route to it; while unseen, the pursuer''s remembered place moves to the heard places and its count restarts, and it reaches the player within 1.5 × L_h / walk_speed + 2 s of the first heard tick, where the same navigator without hearing does not and forgets at give_up_s within a tick, as does a hearing one when the player stops without moving on. Noises are server-only, in no datagram and no save'
  - 'Replanning: an edit that closes the route a pursuer is on, mid-pursuit, is replanned, and the pursuer arrives within the same bound measured from the edit over the new route'
  - 'Separation: in a pack of eight pursuing one player over the wall course, started apart by the content''s minimum (0.5 m for zombie_1), every member arrives within the course''s bound, computed from where the pack starts. The door zone is a box fixed in metres from the course''s walls before the run, never read from navigation: the centres from 2.0 m before the wall''s near face to one voxel past its far face, within 2.0 m of the door''s middle line. The pack starts outside it, and every pair is counted on at least 10 ticks before either member first enters it. Spacing is sampled at the end of each tick, after the mobs step. Over the window from the course''s start tick to the last arrival, for each pair, over the ticks both pursue and neither stands in the door zone, the two centres are closer than the content''s minimum on at most 10 % of those ticks; and over the ticks after both have left the door zone beyond the wall, to the window''s end, on at most 10 % of those. Spacing gives way only at the door: on every tick a pursuer''s push is dropped, the place it stood when that push was read, as the tick''s mobs began to step, is in the door zone. This is by soft separation in steering, with no hard collision between actors (call 9; the owner, drive-calls/separation-criterion, adopt, 2026-12-18)'
  - 'Data: the walkability graph and the flow fields, keyed by remembered goal places and shared by the pursuers of one goal from a bounded pool per class, are derived and server-only (in no datagram and no save). They are sized at freeze from one sizing description, which both allocation and accounting use, with the worst case stated for cells, edges, the queue, and all complete slots and the build slab per class. A saturated legal fixture fits that size, and they allocate nothing across steady ticks with a pack pursuing and edits landing, held by the counting-allocator test; an edge carries a kind and a cost, and ground is read through movement''s shapes, so a costed bash edge (D-3SOHCVQ423MB7P2D) and corpse ground (B-RMV4ODXLXYLFTNGH) are additions, not rework'
  - 'Cost: navigation''s work in a tick never exceeds the content''s budgets (module test). One budget covers graph builds and field relaxation; separation has its own bound, mobs × candidates, even when the whole pack shares one bucket. The work is counted in the server''s stats, and the world scenario''s hunt phases on the reference machine report it beside tick CPU p99 with navigating hunters, against told''s steering-only baseline of the same phases'
  - 'Play: the clean and impaired demo servers run a course with a wall and a staircase of whole-block steps, zombie_1 navigating it, and the owner has played it'
---

# slice/flow

## Purpose
Milestone horde's slice 3, the frontier's navigation rung (criterion 2): a small pack of zombies finds its way to a
player around walls and up and down stairs, where steering alone stalls. It is the first rung where a horde chases
rather than gathers, so it is played as soon as the first pursuer paths.

## Scope
In:
- navigation's three layers but bashing (D-ZCXI4AUT53R6AEKI): a walkability graph per held chunk and body class with
  corner anchors (its regions and portals are horde slice 5's, drive-calls/2026-12-17-flow-regions), a flow field per remembered goal place and body class from a bounded
  pool, local steering with soft separation;
- the kind's optional `navigation` entry that selects it (D-SAINYWY2CZTTDPCV), zombie_1 taking it;
- the hunt's knowledge of a player it has lost from sight: where it last saw or heard them, never where an unseen
  player is (the owner, drive-calls/2026-12-16-flow, unseen-pursuit = last-seen), the same for every hunting kind;
- a minimal hearing (1d): noises from players' walking, landing and building within a straight-line radius, from
  content, taken by a hunting mob only from the target it holds, and by a wandering mob from the nearest player it
  hears, which it then hunts (the owner, drive-calls/2026-12-16-flow-1b, wander-hears = yes-now);
- replanning on edits and on residency's reuse of places, whatever made them;
- the demo course from generated buildings, the client manual, the measured runs below.

Out:
- ladders and the climb mode: slice 4, which adds ladder edges per body class to this graph;
- bashing (D-3SOHCVQ423MB7P2D) and corpse ground (B-RMV4ODXLXYLFTNGH): survival-loop; the graph only leaves room;
- the 256-pursuer tick gate with an edit burst (P256), and pursuit beyond the held chunks: slice 5;
- hard collision between actors (call 9);
- stair blocks, with their collision, mesh, prediction and the navigation over them: B-M2JZ2DIJE4SPQOWB, their own
  slice with ramps (the owner, drive-calls/2026-12-17-stair-blocks, defer);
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
- **Beside it:** slice/ramps (milestone vehicles) changes movement's ground. Its activation verifies navigation over
  its ground query; the geometry contract shared with stair blocks went with them to B-M2JZ2DIJE4SPQOWB.
- **Budgets** (D-CBCY4M2MH23FPM7A, the reference machine): tick CPU p99 8 ms. Told's unchanged-sender baseline
  already breached it with 32 hunters (p99 13,951 µs, perception's floods, B-YHZKS4NJBEIHOW4T), so this slice
  reports navigation's own share by its counters beside the tick, and the tick gate at scale stays slice 5's.
- **Runs, named up front** (one serial queue on the reference machine): `mise run deploy U-XFKJDTOISW6S4YUI
  scenario-world` after step 1b and after step 4b. No frame run: the slice draws nothing new.
- **Appetite**, by relative effort and no dates (the owner's preference): the slice is ten tasks (PLAN.md). The
  tracer, steps 1a to 1c, is about four 1a's: 1a one and its review's fix round a third; 1b about two, of which the
  corner anchors, their proof and the lookup are about a third, and goal-keyed slots with cohorts and placing about
  a third over seat-keyed fields; 1c a third. Hearing, 1d, is about one 1a and a fifth, after the tracer's play, of which
  waking a wandering mob is a third and staging its courses' routes (PLAN.md, Route readiness) the fifth. Past either, the lead re-scopes rather than extends. The owner chose the real body
  with corner anchors (body-for-doorways = keep-real-body), the middle option of DESIGN.md's Body for doorways:
  narrowing zombie_1 was about half the anchors' effort and a pill collider several times it.

## Next
4b's squeeze is built and reviewed to the Separation criterion the owner adopted (drive-calls/separation-criterion; the
Evidence, Step 4b squeeze build, has the figures and the sweeps), and its scenario-world run is taken (Evidence, beside
main's). The owner played the `demo-pack` course, clean and impaired: it plays as described (play/demo-pack, 2026-12-18). Every step is done, so the slice goes to finalize next. The sheet's strict rule is printed beside the
asserted share, so the owner can tighten to it on a measurement with no new build.

The scenario-world run is taken before ladder's step 3 merges (it moves the worldgen pin and the scenario-world baseline with ladder shafts); if ladder's step 3 lands first, the run's report names its merge commit. Ladder also adds a required `climbable` flag to every block, so if ladder merges first, a rebase will need a one-line edit in each pack.

**Why the adopted criterion reads as it does:**
  - *The door zone.* The lane is 0.3 m wide, so it holds one body abreast; a single file with centres the minimum
    apart fits it, so the old criterion is not impossible, but the bounded attempt found no robust setting that
    passed it: its one pass was an island among failing neighbours, and the failures were pairs in file under 0.5 m
    for 15 to 20 ticks of 150. Exempting the door's ticks lets the pack press together there, which is the owner's
    squeeze. The zone is not independent of the mechanism: 2.0 m is the squeeze's reach along each axis at the
    widest setting the sweep tries (DESIGN.md, Where it reaches: (`squeeze_cells` + 1) × 0.5 m, lookup included;
    1.5 m at the shipped 2), and it holds the queue the attempt saw, 0.3 to 1.0 m behind the pair flush to the
    wall; the far edge holds a body on the passage's last cell. What keeps the test from grading the squeeze by its
    own notion is that the box is fixed in metres before the run and every dropped push is checked against it. A
    box per axis and not a radius, as the reach is per axis and a radius of the same reach would take in more of
    the approach.
  - *The start outside it, and the approach counted.* The zone must not hide the pack's start: the earlier 2.5 m
    zone took in six of the eight start places, so under `adopt` 27 of the 28 pairs began exempt. The start cannot
    move further west, as the arena's floor ends there, so the cluster moves aside from the player's line, 1.75 m
    clear of the zone's edge, and the course requires each pair's approach to be counted for at least 10 ticks, a
    metre's walk.
  - *Either member.* A pair is at the door while one of them is in it: the follower still in the lane as the leader
    steps out of it is the squeeze itself, and counting it would charge the door's single file to the pairs again.
    The spread clause then holds every pair once both are out. The course also prints the share under the strict
    rule, so the choice between them rests on a measurement once it runs.
  - *Spread after the door.* The owner's "the pack must spread again after the door"; it is the old check's window,
    starting where the exemption ends rather than at the wall's face.
  - *The start at the minimum.* The criterion is about what soft separation keeps, not about undoing a placement:
    a start 0.4 m apart spent about 6 of a pair's 15 allowed ticks opening a cluster the test placed. Spreading a
    cluster placed too close stays the module tests' (`nav/tests/separation.rs`, two on one point pushed apart).
    The course requires the unpushed control, started at the same pitch, to fail the counted share, so that the
    push and not the start or the exemption is what passes; that is a required result, measured: the unpushed control's worst pair is nearer than the minimum on 1.000 of its counted ticks, and it reads nobody. The bound
    is recomputed: the cluster's middle, and with it L, moves with the pitch and the rows, so 168 ticks was the old
    start's (about 189 by hand for the new one).
  - *Confinement.* The owner's "only while the pack is congested at the door", made checkable on the pushes
    actually dropped, where each was decided.
  - *The sampling instants.* The course reads places after each tick; a push is decided from where the pursuer stood
    before it stepped, so the confinement names that place, and the spacing the end-of-tick one.

The course prints the share `adopt-strict` would count beside the asserted one, so the owner can tighten to it on a
measurement with no new build; a queue that keeps the minimum in file through the lane stays a later refinement, if
play shows stacking at doors reads badly.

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

Step 1b's scenario-world run on the reference machine (`mise run deploy U-XFKJDTOISW6S4YUI scenario-world` at ef17cd6d,
main as 1b merged it; rob1, powersave, the host quiet at 0.1 %; stored as `20261217T020035Z-scenario-world`, no anchor
pinned so none compared; the harness judged it: failed on `world.tick` only, every other budget held; the logs are
`/scratch/agent1/mork/955ba7ee1f3a/deploy/U-XFKJDTOISW6S4YUI-ef17cd6da5/scenario-world`). Tick CPU p99/p95 us, beside
told's steering-only baseline (59b113c9, its Evidence): stand8 447/435 (335/303), hunt (1 hunter) 13055/3775 (391/363),
hunt32 16895/13695 (13951/12671), hunt128 20735/17663 (15871/14335), full8 1199/1135 (1167/1087); the run's worst p99
22015 (17407). Navigation's counters (mean work units a tick against the 1939 that hunt32 and hunt128 show; fields
built, routes taken, released, mob-ticks steered without a route, the oldest route's age in ticks): hunt 171.2, 1, 1,
0, 26, 913; hunt32 1939.1, 31, 178, 0, 6758, 2; hunt128 1931.3, 35, 965, 0, 34395, 14. Hunters active 28.4 and 117.1
(27.0 and 103.2 at the baseline), mobs stalled 0 at both, light floods 5582 and 5554 (5572 and 5638). Breaches:
`world.tick` at hunt p99 13055, hunt32 p99 16895 and p95 13695, hunt128 p99 20735 and p95 17663, run p99 22015 and p95
14847 (8000 budget); the baseline already broke it at hunt32 and hunt128. Read as it stands, not tuned: against the
baseline navigation adds about 2.9 ms (hunt32) and 4.9 ms (hunt128) at p99, and the one-hunter `hunt` phase, which was
far under the budget, now breaks it at p99 only (p95 3775): a spike in about a tick in a hundred, which the counters do
not attribute (a graph build's cost has no counter of its own); and about a quarter of the many-hunter phases'
mob-ticks steer without a route (6758 of about 28,000, 34,395 of about 117,000). Nothing was changed for it.

Review 62, finding 3 (an edit's reach to the source of a downward edge): 1b's `edit_region` already reached
`drop_layers() + 2` above an edit, so the code held and the planned contract's "one above" was the wrong side
(DESIGN.md, Invalidation, now says it). Proved by `nav/tests/edits.rs`, which builds the graphs of a maximum drop
(slab at layer 16, a pad at layer 13: rest 17 to rest 14, across a chunk layer, with the pad on a chunk face in x and
in z too) before and after the last voxel of the landing is taken out, and holds every graph that changed to the
places `edit_region` names for that edit, and by the Arena course `removing_and_restoring_the_landing_of_a_maximum_drop_rebuilds_its_source_s_graph_across_a_chunk_layer`:
the source's cell has its edge, the landing's top layer is removed (two graphs rebuilt, the edge gone, a field built
over them) and restored (two rebuilt, the edge back, the pursuer holding a route). Both fail with the region's
height cut to one above the edit.

The one-hunter hunt phase's p99 (391 us at told's baseline, 13055 us in 1b's run): every unit of a tick's work was
priced one, and they are not alike. Measured by hand over a 5 x 4 x 5 box of chunks generated beforehand (held, as
production hands a graph its chunks; `nav::tests::price`, test profile, build host): a graph's column scan or edge test
about 4.7 us (83648 of them in 395 ms), a field's relaxation about 132 ns (31024 in 4.1 ms), a ratio of about 36. A
first measurement that generated terrain on each query read 8138 ns against 82 ns, a ratio near a hundred, and is not
what production pays. At a unit each, 2000 units of graph steps ran a tick 5 to 13 ms (a throwaway local build with a
stage timing on any nav tick over 4 ms: all of them held a build whose graphs were being stepped, 28 ms the slowest).
The graph step now costs `GRAPH_UNIT` = 64 units, a tuning weight above the measured ratio, and a step is paid in
full before it runs (the remainder carried in the graph's slot across ticks), so a tick never spends more than the
content's budget, 12000 (a target of about a millisecond and a half, not a guarantee). Locally (build host, loaded, not measured): hunt p99 3167 us before
and 839 after, the route taken from tick 426 rather than 89; hunt32 p99 5759 and 4991; hunt128 6527 and 6719.

The fix's scenario-world run on rob1 (`mise run deploy U-XFKJDTOISW6S4YUI scenario-world`, stored as
`20261217T032302Z-scenario-world`, failed on `world.tick` only; no anchor, nothing compared), tick CPU p99/p95 in us,
beside 1b's run and told's baseline (59b113c9):

| phase | this run | 1b's run | told baseline |
|---|---|---|---|
| hunt (1 hunter) | 2559/1999 | 13055/3775 | 391/363 |
| hunt32 | 17663/15487 | 16895/13695 | 13951/12671 |
| hunt128 | 24319/18943 | 20735/17663 | 15871/14335 |
| run worst | 22783/15103 | 22015/14847 | 17407/12543 |

The one-hunter phase is back under the 8 ms budget (route from tick 426, `oldest_route` 574 of 1002 ticks, `work_per_tick`
5097). hunt32 and hunt128 are not fixed: still over, a little more than 1b's run and by more than told's baseline
(+3.7 ms and +8.4 ms at p99). Not claimed fixed, and the cause is not established: the run did not time the stage or
split graph from field work. hunt128's `mobs.stalled` was 2674 mob-ticks (0 in 1b's run), 112 hunters active of 128
(117.1); a stalled mob (a position that lost residency) is not a route-less one, and which positions lose it is the
follow-up's first question (Harvest). The fix round's run, below, reports the split.

The fix round's scenario-world run (`mise run deploy U-XFKJDTOISW6S4YUI scenario-world` at 6b24830d, stored as
`20261217T041713Z-scenario-world`, failed on `world.tick` only, nothing compared), tick CPU p99/p95 in us beside the
two earlier runs:

| phase | this run | pricing run | 1b's run | told baseline |
|---|---|---|---|---|
| hunt (1 hunter) | 2783/2015 | 2559/1999 | 13055/3775 | 391/363 |
| hunt32 | 18175/15231 | 17663/15487 | 16895/13695 | 13951/12671 |
| hunt128 | 23039/17663 | 24319/18943 | 20735/17663 | 15871/14335 |
| run worst | 24063/15103 | 22783/15103 | 22015/14847 | 17407/12543 |

What the new figures show (navigation's own stage, thread CPU a tick, graph and field work apart):

| phase | graph / field units a tick | nav stage mean / p99 / max (us) | hunters active | `mobs.stalled` | route-less hunter-ticks | routes taken / fields built |
|---|---|---|---|---|---|---|
| hunt | 4997 / 94 | 605 / 2239 / 6340 | 1 | - | 26 | 1 / 1 |
| hunt32 | 6680 / 4904 | 2889 / 7167 / 8098 | 28.2 | 881 | 6452 | 643 / 108 |
| hunt128 | 0 / 11167 | 5423 / 13055 / 14975 | 118.6 | 0 | 21929 | 6743 / 277 |

- The navigation stage's mean CPU per charged unit is about 120 ns in hunt (605 us over 5091 units, mostly graph)
  and about 490 ns in hunt128 (5423 us over 11167 units, no graph stepped). These are whole-stage figures that include
  scheduling, refresh and routing, not isolated operation prices; at the hunt128 rate 12000 units would be about
  5.5 ms, not the 1.5 ms target. Nothing re-tuned: the budget is the owner's.
- The navigation stage's p99 (13 ms in hunt128, 7 ms in hunt32) and the tick's p99 (23 and 18 ms) need not describe
  the same ticks, so the rest of the tick is not their difference; where the tick goes per tick is not split out yet.
- Route latency is not measured on this host: no first-route tick is reported. Its proxy is the share of hunter-ticks
  steered without a route, 23% in hunt32 and 18% in hunt128 (the one-hunter phase, by a local run, took its route from
  tick 426).
- hunt32's 881 stalled mob-ticks and none in hunt128 (2674 in the pricing run, 0 in 1b's) say residency stalls vary
  run to run and are not a navigation cost; which positions lose residency is the follow-up's (Harvest).

1c's door, found with no new mechanism: `nav/tests/doorway.rs` (ignored; `search_a_door_the_graph_walks_through`)
builds zombie_1's graph and a player's over the chunks about a generated building's door and asks for a route from open
ground at least ten voxels out to the room inside. Over 400 seeds from 1618033988749 (six plots each, level ground
three columns out from the door as a prefilter) it tried 55 doors and three walked for both classes, at the same cost:
seed 1618033988947 plot (1,0) (one storey, x 153 to 178, door in the south wall at x 164 and 165 on z 14, two voxels
short of the chunk row's edge at z 16, so a route to the room crosses a chunk boundary), 1618033988969 plot (-1,0)
(three storeys), 1618033989017 plot (0,0) (four storeys). The demo set `demo-doorway` is on the first. The course's
test, `sim::doorway`, runs the compiled set in the sim's arena at the shipped budget (12000), with no rewriting of
the remembered target. The zombie stands on the door's line and sees the player in the room (4 voxels in, on x 165,
a line a 0.7 m box cannot walk straight through the two-voxel door on); the first route over the building's chunks
takes about 390 ticks, longer than the 150 the zombie remembers, so the player stays in its sight until the route is
adopted and then steps out of it. Navigator: route adopted at tick 390, the doorway crossed at 396, within reach of
the last-seen place at 399 (bound: 30 ticks after adoption, from a 2.5 m path at 3 m/s with 1.5 m reach, by hand
about 10). Steerer (navigation off, same sight for the same ticks): bumps the frame, never crosses, never arrives;
what it saw is the same place, so the difference is the route. The wall course at the shipped budget
(`sim::pursuit`, the doorway two voxels wide) holds as well, its target re-remembered each tick until a route is
adopted; the other pursuit tests keep a `QUICK` budget, which isolates the scheduler and not the latency. A zombie
more than the sim's reach from every player is stalled (not stepped), which sets how far the spawn may lie from it.
The first-route latency was left alone (no cheap cut within the work bound); the owner's call is the memory or the
budget, and the course is staged as the README's manual says.
- 1c on the demo: build 1d34cd6aa1, set demo-doorway, port 7780 clean and 7781 impaired (50 ms, 2 % loss), fresh
  world /scratch data. The owner played both: credible (drive-calls/2026-12-17-review-63, doorway-play = credible),
  as staged; it does not show pursuit that loses sight before a first route (B-4OPG7C7TW2V3CIVT)
- The shared hunt's exact proof of perception work is back (review 63, finding 2): the crowd test runs the all-round
  control (`hunt_all_round`) in the same shared world after the navigating hunt, and asserts `perception_lights == 8 *
  hunt_ticks` over its window with the tick minimum and the enclosing `perception_unavailable` readings; the
  navigating hunt keeps its counters and its range check, which bounds the work and proves no more.
- Step 1d, hearing (`server/src/hearing.rs`, `server/src/sim/hearing.rs`; gate: check, analysis and test pass, 1595
  tests, nextest 57.7 s, `mise run test` 161 s wall against 151 s before, on the loaded build host):
  - Content: the player's `noise` (2.0 m/s, 6 / 10 / 14 m for steps, landings, builds) and a kind's `hearing`
    (zombie_1, navigator, steerer); `mork.test:deaf_navigator` is the control (the key has no dash, so PLAN's
    `deaf-navigator` is renamed). A hunter carries no noise.
  - Noises: one slot a seat, one tick, server-only (the test `no_noise_is_in_the_protocol_the_told_part_or_the_stores`);
    the allocation test's steady ticks run a hearing mob beside walking players and assert noises made and heard, with
    zero allocations on the sim and generation threads.
  - Re-acquiring, `a_hunter_that_lost_sight_follows_the_steps_of_its_target_round_the_wall_to_where_it_stops`: staged
    by real sight through glass until the first route is adopted (104 ticks), the player then moved out of sight as
    `sim::doorway` does; first heard 17 ticks after, 30 noises, seen again at 71, arrived at 99 against 188.7 allowed
    (L_h 8.58 m); `graph_units` flat at 1,205,248; the deaf and silent controls forget exactly at give_up and the deaf
    one never reaches the stop; staging identical tick for tick across all three.
  - Waking (an idle navigator; real wander is `wandering_arena`'s, review 64), `an_idle_navigator_woken_by_steps_walks_to_the_last_it_hears_on_the_graphs_already_built_and_forgets`:
    the warmed graphs (a deaf navigator routed over the chunk by sight, forgot, its field released, `cells_of` built
    for the waker's, last noise's and stop's chunks), the waker with no target and no route until the first noise; on
    it hunts from the noise's place with no route; the player walks in (first heard at tick 21) and back out on foot,
    the place following each heard step until the last at tick 50, then 12 more walked ticks out of earshot (checked
    every tick: the place stays and the count runs on); it arrives at the last noise's place 69 ticks after (L_n
    6.33 m: the 6 m radius makes the bound 155 ticks, past give_up's 150, so arrival is asserted before the forget,
    which is the stricter) and forgets at give_up after it; never in sight; `graph_units` flat. The player is then put
    out of its sight by a state write, as `sim::doorway` does, for the open floor east gives the mob sight of a player
    who keeps walking once it comes round the baffle.
    The warmed-graphs course passed; the sustained approach was not needed. One chunk holds every goal, so the
    per-goal warm-up was not needed either.
  - Beside them: the radius at +/- 1 cm, sight over hearing, a hunter ignoring a nearer stranger's noise, ties by the
    lower actor id, and the same each run; the manual (README, the doorway) describes the warmed-ground wake.

- Step 2, whole-block staircases (`server/src/sim/staircase.rs`, three Arena tests at the pursuit tests' `QUICK`
  budget, which isolates routing from the first route's latency; no code but the courses was needed). The layout is
  in the module's doc: a tower of four columns by four, a parapet two blocks above its west column, a staircase two
  voxels wide climbing north on its east face and turning west onto it, a strip, a wall two thick and four high with
  a four-wide gap, the ground place beyond. Sight is staged for real (review of step 2): the parapet's upper blocks
  and a window in the wall are glass, the pursuer sees the player and holds them until its first route is adopted
  (12 ticks, the same for each control), the glass is made stone, and the first unseen tick is asserted (target the
  player, place where it saw them, count 1); nothing writes what it remembers. Each course is timed from that tick.
  Each course's route length L is a hand polyline in the test from where the pursuer stands then, its points a body's
  half width (0.7 voxel) clear of each corner (not read from navigation); the bound is 1.5 L / 3.0 m/s + 2 s and the
  course runs for `give_up_s` (150 ticks), so arrival is asserted within both, with sight regained before the memory
  expires. Ticks from the first unseen tick, at 30 Hz:
  - up (tower four blocks, L 6.45 m, bound 156.7): navigator regains sight at 14 at the tower's south-west corner
    (-2.3, 2.2) and arrives at 50, by the staircase to 2.0 m; steerer stalls at the tower's wall on the ground,
    never regains sight; control, the same course with no staircase and its field built and adopted: navigator never
    leaves the ground, never arrives; the same ticks twice;
  - down (tower four blocks, L 10.24 m, bound 213.6): navigator leaves the tower into the staircase's footprint at
    (2.5, 2.7) (a step two blocks down is within the drop limit, so the top step is not the only way on), regains
    sight at 66 at the gap (-4.5, 3.5), arrives at 85; steerer stays on the tower at the parapet, never regains
    sight; the same ticks twice;
  - the drop limit: a tower of three blocks (1.5 m, no staircase, L 6.81 m, bound 162.2): navigator leaves the tower
    by its south edge at (0.5, 2.6), regains sight at 46 at the gap (-4.4, 3.5), arrives at 66, steerer stalls at the
    parapet; the control, four blocks (2.0 m, past the limit) with no staircase: its field was built and adopted, and
    over the 148 ticks it never goes below the tower's top (lowest 2.0 m), never regains sight, never arrives.
  The parapet is there because steering straight west would walk a pursuer off the tower, and a navigator with no
  route would then be routed from the ground: a drop is only measured where nothing else takes the pursuer off.
  Gate: check, analysis and test pass; the suite time is in the log; the three tests run in 0.3 s together.
- Step 4a-i, replanning (module tests, `server/src/sim/replan.rs`, Arena at the content's budget 12000 and box 5x5x5; 3 tests, 0.8-0.9 s together, three runs 0.92/0.77/0.92 s). Positive course, a player's build and the desk's edit alike: staged 39 ticks, edit at the pursuer's 2 m from A's mouth; adoption at t+29 against the 135-tick ceiling (W 1,613,824 units from constants: graph 327,680 + field 9,248 spent, 4 graphs rebuilt of at most 4, one rebuild, one adoption, 29 route-less ticks); cost beside A 50 then 190; arrival at t+103 against the bound 168.7 ticks (1.5 L/walk_speed + 2 s, L by hand through B), by B, never A; the same ticks on a rerun of each variant, the desk's too; the length L is asserted at least twice the direct way, a unit check (review 4a-i). Controls: the steerer never arrives or passes the wall; the sealed pen is adopted at t+28 (ceiling 135, field 1,440), cost at the pursuer's cell UNREACHED asserted on adoption and each of the 291 ticks after it (ceil(168.7 + 150) - 28), each a pursuit without a route, never arrives. Mutations proved: no invalidation (no adoption) and no dirtying of the slot (stale field) each fail the course. Allocation scenario: navigator first, route adopted, desk solid-for-solid edit, graphs_rebuilt/builds_completed/routes_adopted up (no tick ceiling live, review 66 finding 4), then the hunter: three runs 25.69/25.73/25.76 s alone, the helper 1.4 s of them. Suite 105 s of 151 on the build host (unmeasured, 58 s of it rust tests).
- Step 4b, the pack (module tests nav/tests/separation.rs, 7; Arena course server/src/sim/pack.rs, 3 tests, about 0.1 to 0.25 s each). Pack of eight in two rows of four 0.4 m apart, 8 voxels west of the wall and in line with the player 8 voxels east, QUICK budget, over PLAN's two-voxel doorway (voxels 4..=5, off the line, passed only on a lane 0.3 m wide). The bound is 168 ticks (1.5 L/walk_speed + 2 s), L the taut string round the jamb's corners grown by the body's radius, by hand and from the body and walls alone. The pack's test is ignored (squeeze, below); its controls hold: a steerer pack stalls at the wall, and a pack of the unpushed kind arrives at ticks 77 to 85, worst pair nearer than 0.5 m on 1.000 of its ticks, reading nobody. Shipped zombie_1: separation_m 0.5, weight 4, candidates 8; push felt over 1.5 x separation_m (PUSH_REACH), falling linearly to nothing there, a third strong at the minimum; a forward wish is slowed to a stand by a push, never reversed. On the old four-voxel gap (not PLAN's door) weight 4 passed with arrivals 68..156 of 166 and a worst pair on 0.038; it proves nothing of the doorway. Cost of the cap: a pack in one bucket reads mobs x candidates exactly (module test, 40 on one point reads 320), against 1560 pairwise. Allocation scenario: its crowd stands half a metre apart, facing the players, and the candidates it reads across the counted window are at least one and at most crowd x candidates x ticks (620 over 29 ticks in the run taken), with zero allocations; the world scenario reports nav.separation_candidates_per_tick in every hunt phase. Navigation publishes one snapshot a tick, after the mobs step. `separation_m` is validated from 0.05 m (`MIN_SEPARATION_M`) to 4 m, and a module test grids the world's farthest chunk at the minimum. Demo: content/sets/demo-pack.content.ts and README; content places no blocks, so the staircase is the player's to build.
- Step 4b, squeeze (drive-calls/pack-door; the bounded attempt, three designs, no shape shipped). Cause, from per-member, per-tick traces (place, wish, push, move; not committed) of the shipped push on the real course: members stop at the wall's west face, flush to it, in force balance, not against a solid. A wish at full speed is cancelled by any push of a quarter (weight 4), which one neighbour at 0.56 m, or the queue behind, gives; two members straddling the 0.3 m lane (z 2.0 and 2.5 m, 0.5 m apart, each 0.1 m outside it) each wish toward the lane, which is toward the other, and each is pushed by the other away from it with 4 x 1/3 of a push, more than the wish. The sideways push is along the wall's face where nothing blocks, so dropping the push's component into a solid (candidate a) would not release it; the guess that the route points into the wall was wrong. The rest of the pack is held by the same balance, 0.3 to 1.0 m behind, until the front pair clears. Each figure is the last arrival against the bound 168 and the worst pair's share of its pursued ticks nearer than 0.5 m (at most 0.10), whole window. Over the ticks after both members of a pair passed the wall, the worst pair of every row of (b) with no floor, weight 4 to 6.5, a share of 0.5 or less and every member arriving was nearer than 0.5 m on 0.021 at most, so the pack spreads again beyond the door and the fail is in the squeeze.

  | Shape | Members arriving | Last arrival | Worst pair, window |
  |---|---|---|---|
  | Shipped push (weight 4) | 3 of 8 in 400 ticks | 365 | 0.591 |
  | Control, no push | 8 of 8 | 85 | 1.000 |
  | (b) push scaled down while progress is under a share of the wished move, back as it moves, over ticks: 0.5 of the move, 10 ticks | 8 of 8 | 150 | 0.187 |
  | same, 0.3, 10 | 8 of 8 | 154 | 0.117 |
  | same, 0.2, 10 | 8 of 8 | 184, over the bound | 0.109 |
  | same, 0.1, 10 | 7 of 8 in 400 ticks | 207 | 0.107 |
  | same, 0.5, 20 | 8 of 8 | 153 | 0.190 |
  | same, 0.5, 5 | 8 of 8 | 146 | 0.199 |
  | same, 0.7, 10 | 8 of 8 | 125 | 0.472 |
  | same, 0.3, 10, the push never below 0.15 | 8 of 8 | 181, over | 0.365 |
  | same, 0.3, 10, never below 0.3 | 4 of 8 in 400 ticks | 362 | 0.785 |
  | (b) at 0.5, 10, weight 2, 3, 5, 5.5 | 8 of 8 | 135, 142, 151, 154 | 0.311, 0.254, 0.192, 0.156 |
  | (b) at 0.5, 10, weight 6 | 8 of 8 | 148 | 0.095, passes |
  | (b) at 0.5, 10, weight 6.5, 8 | 8 of 8 | 153, 154 | 0.124, 0.253 |
  | (b) at weight 6, 0.45 or 0.55 of the move, 10 ticks | 8 of 8 | 157, 145 | 0.127, 0.152 |
  | (b) at weight 6, 0.5, 6, 9, 11 and 15 ticks | 8 of 8 | 148, 152, 151, 155 | 0.169, 0.178, 0.219, 0.129 |
  | (c) pushed only by those not behind on the route (the route's cost to the goal at the last heading), no scaling | 4 of 8 in 400 ticks | 197 | 0.120 |
  | (c) with (b) at 0.3, 10 | 8 of 8 | 202, over | 0.193 |
  | (c) with ties broken by actor id, no scaling | 1 of 8 in 400 ticks | 73 | 0.325 |
  | same, with (b) at 0.3, 10; at 0.5, 10 | 8 of 8 | 203, over; 164 | 0.256; 0.634 |

  The one pass, weight 6 with 10 ticks at half the move, is an island: every neighbour in weight, share and ticks fails, by 0.03 to 0.12 or by arrival, so it is read as a coincidence of one chaotic jam and not shipped. The scaling (b) does what the cause asks, a deadlocked pack arrives, and the spacing it gives up is in the squeeze: pairs that pass the lane one after the other stand under 0.5 m for some 15 to 20 ticks of a window of 150, against the 15 allowed, and the pack's start (0.4 m apart) takes 6 more. The route priority (c) fails because mirrored positions about the lane share a cost and a tie by id lets a jammed leader hold the rest. The diff of the attempts is not in the branch.

Step 4b, squeeze build (PLAN.md 4b, tasks 1 to 7, each in its own commit):
- Task 1, narrow cells (`Cell::narrow`, `nav/tests/narrow.rs`, 6 tests): the two-voxel doorway has exactly the two
  narrow cells at (15, 15) and (16, 15), the one- and three-voxel doorways, floor, pillar and inside corner none; a
  corridor two wide is narrow along the whole of its length; the diagonal strip's cells (anchors at x - z = 0 and 1,
  on the ground layer) are each narrow, each with a straight exit on each axis and no diagonal; the double lift's cell
  and the stepped basin's (all four straights, all four diagonals lost) are not. The staircases' narrow cells, listed
  by the test: none, on a flight one or two wide and on the turning one.
- Task 2, content: `squeeze_cells` in the navigation entry (identity bytes, `MAX_SQUEEZE_CELLS` = 8, zero allowed),
  2 in zombie_1, the test kinds' one constant and both Rust literals of `separation.rs`; the bound and one over it,
  the refusal naming the kind and the field (`core/src/content/actors/tests.rs`). The structural identity is derived
  from the sources, so it moved with them.
- Task 3, the look-ahead (`nav/descent.rs`: the one `descend` that `Routes::read_heading` and `narrow_within` share;
  `Routes::heading` takes the kind and stamps `bound_at`): over the two-voxel doorway with a field to a goal beyond the
  wall, from two cells before the first narrow cell the answer is true at lead 2 and false at 1, one before it true at
  1, on a narrow cell true at 0, past the last narrow cell false at every lead to `MAX_SQUEEZE_CELLS`, open ground
  false, the same on a rerun (`nav/tests/narrow.rs`); an Arena navigator through the course's doorway is stamped
  bound on some ticks and only within (`squeeze_cells` + 1) voxels of the narrow cells along the axis
  (`sim/pack.rs`).
- Task 4, giving way (`separation::moved`, `Routes::separated`, `NavStats::separation_spared`, the stop's nav line and
  the world scenario's `separation_spared_per_tick`): a bound pursuer the pack pushes moves by its wish and counts one,
  one bound with no one in reach counts nothing, one not bound is pushed as `joined` gives (module test); a pair
  flush to the course's wall gives way on some tick, each give-way is observed by the spared stamp's crowd place within
  the zone, and the counter's rise equals the observed give-ways every tick, reads within pursuers x candidates
  (`sim/pack.rs`).
- Task 5, the Arena course to the Separation criterion (`sim/pack.rs`, ignore removed), squeeze_cells 2, weight 4: last
  arrival tick 157 of bound 189.1 (arrivals 92 to 157); worst pair [5, 7] nearer than the minimum on 0.018 of its
  counted ticks (at most 0.10); after the door the worst pair [5, 7] on 0.025 of at least 55 ticks; the strict rule's
  worst pair on 0.036; the zone exempted 0.390 of the pair-ticks; every pair counted on at least 23 ticks before the
  zone; 196 spared pushes, every one from a place in the zone, every bound member in the zone, the counter's rise
  matching the observed give-ways every tick; most reads in a tick 48 of 64; the same on a second run. Controls: the
  unpushed pack's worst pair 1.000 on the counted ticks, reading nobody (required, held); the steerer pack stalls.
- Final runs after 4b's squeeze: `mise run check` and `mise run analysis` pass; `mise run test` (full suite, unmeasured, no
  measurement lock on this host) passed, 3 m 03 s real (the suite 94 s of its 151 s budget), the allocation test
  passing with the pack.
- Final runs after the review fixes: check and analysis pass; `mise run test` passed, 1637 tests, 2 m 37 s real (the suite
  105 s of its 151 s budget), unmeasured.
- Task 6, the sweep (every cell run on the Arena course, the test kinds' squeeze_cells and separation_weight changed
  temporarily, not committed). Every row passes every course assertion, the controls and both confinements:
  squeeze, weight: last arrival of bound 189.1 / worst counted share / worst share after the door / exempted share
  1,3: 157 / 0.010 / 0.013 / 0.444; 1,4: 165 / 0.010 / 0.000 / 0.449; 1,5: 180 / 0.009 / 0.000 / 0.481;
  1,6: 174 / 0.009 / 0.000 / 0.448; 2,3: 152 / 0.000 / 0.000 / 0.409; 2,4 (shipped): 157 / 0.018 / 0.025 / 0.390;
  2,5: 162 / 0.018 / 0.023 / 0.391; 2,6: 161 / 0.018 / 0.024 / 0.393; 3,3: 154 / 0.019 / 0.025 / 0.384;
  3,4: 158 / 0.010 / 0.000 / 0.382; 3,5: 157 / 0.010 / 0.000 / 0.388; 3,6: 158 / 0.010 / 0.000 / 0.390.
  The shipped (2, 4) and its four neighbours (1,4), (3,4), (2,3), (2,5) all pass, so it ships. The strict rule's worst
  pair stays at 0.062 or under in every row. These are the eight-member course's rows only; the give-way pair test is
  the next bullet.
- Task 6, the give-way pair test across the grid (`a_pair_flush_to_the_wall_gives_way_...`, the same 12 settings, run
  apart from the course). The first sweep, with the pair 0.5 m apart, failed it at all three weight-3 settings, (1,3),
  (2,3) and (3,3), the pair getting through before it was bound; (2,3) is a neighbour of the shipped setting. The pair
  now stands 0.3 m apart (z 2.1 and 2.4 m). Re-run over the whole grid after both that change and the joined push's
  move to `heading_sin_cos`: it passes at all 12 settings, (1,3) to (3,6), so the neighbour rule holds for it too and
  (2,4) ships. The course's 12 rows were run again after the `heading_sin_cos` change and the figures above are
  identical, down to the arrivals.
- Review fix, the joined push's frame: `joined` turned the wish's yaw with host sine and cosine, which can round
  differently from movement's `heading_sin_cos` (at yaw 32768 and a push of [-0.125, -0.125] at weight 4: 63 against
  64); it uses `heading_sin_cos` now, with a module test of that case. Course and sweep figures did not move.
  (`Crowd`'s on-one-another direction still uses host `cos` and `sin` of a golden-ratio turn: only a placement
  tiebreak, not movement's frame; noted for the owner.)

Step 4b's scenario-world run on rob1 (`mise run deploy U-XFKJDTOISW6S4YUI scenario-world` at 4a84d9ed, on main
0188e5f9; stored as `20261218T031207Z-scenario-world`, failed on `world.tick` only, no anchor, nothing compared). Beside
it is main's run at 0188e5f9 (`20261218T015610Z-scenario-world`), which has no separation. The run before it, at
ac55e740, aborted while raising the horde (124 of 128 hunters placed). Main does that on rob1 too, so it is not
this unit's (B-4OAHGWGOWVWDGMBR). Tick CPU p99/p95 in us:

| phase | this run | main | separation reads a tick | pushes spared a tick |
|---|---|---|---|---|
| hunt (1 hunter) | 3231/2431 | 2943/2335 | 0 | 0 |
| hunt32 | 16895/14719 | 18175/15487 | 147.1 | 0.02 |
| hunt128 | 16255/13567 | 21759/17919 | 865.6 | 0.001 |
| r128.concentrated | 24831/13311 | 20991/14079 | 817.6 | 0.065 |
| r128.spread | 1887/1775 | 2047/1919 | 0 | 0 |
| run worst | 24831/15615 | 22783/15615 | | |

- Each phase was run once on each side, and its p99 moves both ways by up to a quarter. hunt128 is 25% faster than
  main, and r128.concentrated is 18% slower. No cost of separation stands out of that noise at this sample size.
- The reads stay under the content's bound of hunters times candidates (128 × 8 = 1024): 6.8 a hunter in hunt128.
- The world scenario spares almost no pushes, because it has no one-lane passages.
- `mobs.stalled` is 0 in hunt32, hunt128 and r128.concentrated on both sides. In r128.spread it is 114027 here and
  107425 on main.
- No missed ticks and no load overruns in any phase.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: navigation's shape: graphs per held chunk and body class built on demand from movement's own box, directed edges, cell fields per remembered goal place and class, shared by the pursuers of one goal from a bounded pool of slots per class, built backwards from a goal snapshot in a build slab under a per-tick work budget and adopted by the build's cohort (DESIGN.md)
- [x] decision: a stair block is four palette ids, one per facing: transferred to B-M2JZ2DIJE4SPQOWB with the stair blocks (owner, 2026-12-17)
- [ ] decision: the generated buildings' doors are two voxels wide (`core/src/world/worldgen.rs`), and movement walks them off-centre, but the graph's anchors are column centres where the 0.7 m box needs three clear columns, so 1a's graph had no cell in the door and no route through it (1a's soundness held: the graph misses routes, never invents them). The owner ruled the real body kept (body-for-doorways = keep-real-body), and 1b anchors a 0.7 m class's cells at voxel corners, so a two-voxel gap has a lane of cells, a one-voxel gap none, and every place the box stands has a cell at one of the four corners of its column (a test over eight fixtures): 4 cells a column, no stored offset. Variable off-centre anchors stay the fallback should a proof find a route only they admit
- [ ] learning: nav names no seat: `NavLimits.fields` sizes the per-class field pool, whose policy 1b sets
- [ ] learning: the bucket queue is an intrusive doubly linked list per cost bucket (next and prev per cell, 8 B), not the design's 8 entries a cell; a ring of `max_edge_cost + 1` buckets, where the dearest edge is the dearer of a straight and a diagonal step plus the dearer of a rise and a drop (zero steps are refused at load)
- [ ] learning: an edge stores the target's rest layer and chunk-layer offset (-1..=1), not a level index; a cell hangs over a ledge where its footprint rests on the highest support under the 3 x 3 columns
- [ ] learning: one build slab per class, not one shared, as classes' cell counts differ
- [ ] learning: `movement::Collider` is now public (and `SKIN`), so that whatever plans a move asks the box the step collides with
- [ ] perf: 1a done: graph builds and field relaxation are counted in work units (one per column scanned, per transition tested, per direction's predecessors read) and resume under any budget; the footprint at the demo defaults is measured above; nothing is timed. Not done: time per unit, the budget's setting from content, the allocation test (1b), regions.

- [ ] backlog: nav's movement proof (`nav/tests/proof.rs`, the staircase fixtures) climbs straight flights only towards +x, and its turning staircase is three voxels wide; the other three facings of a straight flight, up and down, and a turning one two voxels wide are not walked by `movement::step` edge by edge (step 2's Arena courses climb north and turn west, two wide, but prove arrival, not each edge)
- [x] backlog: recorded as B-IZCKTFB64LTVZQRD, with first-route latency, route-less steering and residency stalls told apart; cold-start pursuit as B-4OPG7C7TW2V3CIVT (the direction review, 2026-12-17). Horde scale gate: hunt32 and hunt128 tick p99 stay over the 8 ms budget (17663/24319 us in the pricing run, 16895/20735 in 1b's, 13951/15871 at told's baseline); find where the tick time goes (the fix round's run has the nav stage's own p99 at 13 ms in hunt128, and its mean CPU per charged unit at about 490 ns there against about 120 ns in the graph-heavy one-hunter phase, so the weights may be off; a per-tick split of the stages is not taken yet), a first-route tick figure, which positions lose residency (hunt128 stalled 2674 mob-ticks, against 0 in 1b's run) and keep `mob_stalled` apart from route-less steering; a performance follow-up under the horde milestone's scale gate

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
- 2026-12-17 1b's scenario-world run taken (1c's branch, at ef17cd6d): world.tick breached as at told's baseline, more so; recorded in Evidence, nothing tuned
- 2026-12-17 review 62 finding 3 proved (1c's branch): edit_region's drop reach held; tests added, DESIGN.md's contract corrected
- 2026-12-17 1c's course found to need a world-placement mechanism (no content placement stands an actor inside a building; no seed has a flat approach to a door): reported to the lead, not built
- 2026-12-17 the one-hunter hunt p99 traced to unpriced graph steps (8 us an edge test against 82 ns a relaxation): graph steps cost 64 units, the budget 12000
- 2026-12-17 1c's door found by search (no placement mechanism needed): demo-doorway on seed 1618033988947, its course's test and manual entry built; the owner's play remains
- 2026-12-17 the owner answered drive-calls/2026-12-16-flow-body: body-for-doorways keep-real-body (corner anchors, now in 1b's scope); wording-woken as 'sensed a player ... where it last sensed them'; and no time estimates to the owner, relative effort between choices where it helps
- 2026-12-17 1c fix round (review 63): a graph step paid in full before it runs, the doorway course proved at the shipped budget against a steerer, price evidence over held chunks, the nav stage timed and graph and field work split in the scenario-world report, horde regression not claimed fixed (Harvest)
- 2026-12-17 1c fix round's scenario-world run taken (6b24830d): hunt back under budget, hunt32 and hunt128 over it; nav stage 13 ms of hunt128's 23 ms p99, a field unit about four times the price test's; Harvest names the follow-up
- 2026-12-17 owner: doorway-play = credible; direction review run (horde/direction-flow.md): start 1d with staged route readiness
- 2026-12-17 1c closed; 1d's plan revised for the direction review (hearing staged to a route, waking over warmed graphs, the manual to what they show); follow-ups B-4OPG7C7TW2V3CIVT (cold-start pursuit) and B-IZCKTFB64LTVZQRD (scale) recorded
- 2026-12-17 the plan review of 1d (astra) taken: staging by real sight with the turn to unseen asserted, reroutes held to field work (`graph_units` flat, goals in staged boxes), the manual's waking line following the course that passes, residency stalls given per phase and run
- 2026-12-17 step 1d built: hearing (noises, re-acquire, wake), its courses and the manual; gate passes
- 2026-12-17 1d review (astra) taken: the waking course walks out of earshot on foot, the tie run reverses the seats, the manual claims no arrival after a build, the cost reads as built; gate passes
- 2026-12-17 step 2 built: Arena courses up and down a turning whole-block staircase and the drop limit, navigator against steerer and controls (`sim/staircase.rs`); the graph needed no change
- 2026-12-17 step 2 review (astra) taken: sight staged by glass made stone with the first unseen tick asserted and regained sight recorded, refusal shown by the lowest height and a field built and adopted, descent through the staircase's footprint, hand routes kept a body's half width from each corner, the proof's coverage gap in Harvest; gate passes, suite 105 s of 151 s (unmeasured)
- 2026-12-17 review 64 fixes (findings 1, 4): a returning character is placed grounded where its box rests on a solid voxel (`movement::rests_on_solid`) and falls and lands, heard, where the ground was dug away; the waking and one-noise courses run with wandering hearing kinds (an actual leg before the noise, the noise over it, wandering resumed after forgetting), the controls wandering on; the idle waker of the waking course is named idle; the Next cursor advanced to stair blocks
- 2026-12-17 review 64 finding 7: `noise` is refused on every kind but the player's, naming the kind; the identity test's added kind copies the crawler and its player change moves the noise with it, now a structural change
- 2026-12-17 main red fix: the allocation test's one listener (a steerer: idle and targetless until a noise wakes it) woke in an early span and then hunted by sight or stood out of earshot, so whether a noise was heard in the counted spans rode the host's speed; a listener now spawns facing directly away (-90 degrees) at each span's start and stays until that span has seen `noises_heard` rise, so every span hears
- 2026-12-17 review 65 finding 3 (allocation navigation windows): the lifecycle reads the navigation counters before its navigator exists; the crowd holds a route of its own (no older than the crowd, after the hunters are gone) before its counted observation, which starts at that snapshot, and the oldest route is shown held across it by its age growing by the navigation's own tick numbers between the two snapshots (`NavStats::tick`, published with the gauges under their mutex, so missed periods count as the ages count them and no skew is allowed), not by the cumulative completed builds; the allocation baseline still encloses both. 3 of 3 passes under 24 busy processes (24.3 to 24.8 s, 23.9 to 24.2 s before)
- 2026-12-17 owner (drive-calls/2026-12-17-stair-blocks): stair blocks leave horde for their own slice with ramps (B-M2JZ2DIJE4SPQOWB, draft on branch draft/stair-blocks); flow does 4a, then 4b with whole-block stairs only
- 2026-12-17 4a planned (PLAN.md): 4a-i replanning proved at the shipped budget with 1b's mechanism and a stated tick bound, 4a-ii regions in the graph (labels and a boundary list per place, portals read through edges), 4a-iii a build's region prepass ending unreachable builds; owner question R (regions now or with slice 5); 3a–3c marked moved to B-M2JZ2DIJE4SPQOWB, 4b's course whole-block stairs only, horde's slice 3 and rung 3 to match
- 2026-12-17 4a plan review (astra) taken: the tick bound held to an isolated warm course with a ceiling computed before the run, adoption asserted apart from arrival; a sealed pen control asserting no heading; refusals keyed by the pursuer's own region and lifted when it leaves; the rest band from the transition's contract with a per-cell oracle; labelling timed before it runs atomically, marks reset each start; edit-specific allocation evidence; stair blocks' criteria, scope and design marked transferred to B-M2JZ2DIJE4SPQOWB here and in horde
- 2026-12-17 4a plan verification taken for 4a-i: every held place of the field's box warmed explicitly (a superset of the graphs a rebuild can request), tick ceilings worked out (135 ticks for the course, 176 for the allocation edit), the allocation navigator's route established before the steering hunter starts, its edit solid for solid; 4a-ii and 4a-iii carry the verification's two open findings and wait on them and on question R
- 2026-12-17 owner (drive-calls/2026-12-17-flow-regions): slice-5: regions and portals move to horde's slice 5 with their first consumer
- 2026-12-17 regions moved: 4a is 4a-i alone; 4a-ii and 4a-iii, with their open findings, carried to horde's PLAN.md section 5; the Replanning, Data and Cost criteria lose their region wording as the review's option (b) gave it; DESIGN.md's region section marked carried; horde's slice 5 row and Done-when gain the regions
- 2026-12-17 4a-i built: Routes::warm_box, unbuilt_in_box and cost_at (test-only), sim/replan.rs, allocation restaged; PLAN.md 4a step 3 drops the live tick ceiling (review 66 finding 4).
- 2026-12-18 4b built: separation (grid, candidate cap, push reach and weight), demo-pack set, tests
- 2026-12-18 4b review (astra): fix first, 1 high (door widened to four voxels), 3 medium, 1 low; on the one-metre door no push weight tried passes both arrival and spacing, so it stops for the owner
- 2026-12-18 owner (drive-calls/pack-door): door = squeeze; their comment, that mobs should bash built blocks, is read against D-3SOHCVQ423MB7P2D (bashing, survival-loop)
- 2026-12-18 4b squeeze, bounded attempt: the pack runs PLAN's two-voxel course with a hand bound of 168 ticks, a steerer control and a spread-after-door check; the shipped push arrives 3 of 8; progress-scaled push, route-priority push and the two together tried (Evidence); none passes robustly, so the pack's test is ignored and no mechanism ships
- 2026-12-18 4b review findings 2 to 5: the allocation crowd stands in reach of one another and requires positive, bounded reads; `separation_m` from 0.05 m; one navigation publish a tick after the mobs step; the falloff described as it is
- 2026-12-18 4b squeeze, design round: spacing gives way to a pursuer bound for a narrow cell (one lane, from the graph's mask) within `squeeze_cells` and pushed by the pack (DESIGN.md); PLAN.md 4b's tasks; the Separation criterion's new wording proposed to the owner (Next)
- 2026-12-18 4b squeeze design review (astra), fix first, taken: narrow is no diagonal out-edge (the zigzag lane), the reach bounded in steps and conservatively in metres, the door zone 2.5 m, confinement on pushes actually dropped at their start-of-tick places and reconciled with the counter, every navigation literal aligned, the sweep's neighbours defined, the bound recomputed, the control's failure a required result; the sheet's four options with `queue`
- 2026-12-18 4b squeeze design review round 2 (astra), fix first, taken: the door zone a per-axis box of 2.0 m
  sized for the mechanism and so named, the start moved aside out of it with each pair's approach counted for 10
  ticks; narrow also needs a straight exit missing (the stepped basin); both Rust navigation literals; the sheet's
  evidence qualified, `keep` given its open-ground and wide-gap courses; `adopt` still recommended, the strict
  share printed
- 2026-12-18 4b design reviewed in three rounds (astra): every finding fixed; the zone is a conservative proxy for the door; ready for the owner's separation-criterion sheet
- 2026-12-18 owner (drive-calls/separation-criterion): adopt; the Separation criterion takes the door zone, the approach counted, the spread after the door and confinement; 4b builds to it
- 2026-12-18 4b squeeze task 1 built: `Cell::narrow` and its module tests
- 2026-12-18 4b squeeze task 2 built: `squeeze_cells` in content, bounded at load
- 2026-12-18 4b squeeze task 3 built: the shared descent, the look-ahead and the bound stamp
- 2026-12-18 4b squeeze task 4 built: a bound, pushed pursuer moves by its wish and is counted
- 2026-12-18 4b squeeze task 5 built: the Arena course to the adopted criterion passes; ignore removed
- 2026-12-18 4b squeeze task 6: the sweep, every cell of squeeze_cells 1 to 3 by weight 3 to 6 passes; (2, 4) ships
- 2026-12-18 4b squeeze task 7: separation and pack docs, the README's pack at a door
- 2026-12-18 4b squeeze unit review (astra) fixes: the give-way pair re-run over the whole grid and recorded apart from the course sweep, the joined push in movement's frame, Next moved on
- 2026-12-18 scenario-world on rob1 at ac55e740 (20261218T021920Z) aborted in raise_horde: 124 of 128 hunters placed; main raises 128 — being diagnosed
- 2026-12-18 4b's scenario-world run taken (4a84d9ed, 20261218T031207Z): world.tick only, as main; no separation cost out of single-run noise; recorded beside main's run
- 2026-12-18 the owner played demo-pack at dd3f3c54, clean and impaired: plays as described (play/demo-pack); 4b goes to main
