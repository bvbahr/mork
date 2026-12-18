# Plan

## Steps
Tests follow AGENTS.md's "Adding a test": a module test first; a server only where the shared world scenario already
runs one. The courses are module tests on the sim's `Arena` (`server/src/sim.rs`, its tests), which lays blocks by
`Sim::edit` and steps ticks with no network; it gains walls and staircases. No new server test is planned.

**Courses.** A pursuer routes only to where it last saw or heard the player (the owner, drive-calls/2026-12-16-flow,
unseen-pursuit = last-seen), so a course puts that place where steering stalls: beyond a wall the pursuer sees over
and cannot step (two blocks), or up a staircase that turns away. Each course is laid in the Arena with its route
length L measured by hand in the test (a polyline along the course, not read from the nav), and states:
- the start tick, the tick the player leaves the pursuer's sight;
- the player's last-seen place, and where the pursuer regains sight of them, reached before `hunt.give_up_s` runs out
  at walk speed;
- the bound, 1.5 × L / walk_speed + 2 s from the start tick.

It runs twice, with `mork.test:navigator` and with `mork.test:steerer`. Both take zombie_1's habitus, sight and hunt
and differ only in the `navigation` entry. The existing `mork.test:hunter` keeps its tests.

**Tracer (1a to 1c):** one wall course across a chunk boundary through a generated building's two-voxel doorway, no
stairs, playable on the demo. Its relative size is in STATE.md, Appetite. Hearing (1d) follows the tracer's play.

**Route readiness.** A first route over graphs not yet built outlasts what a zombie remembers (1c: about 390 ticks
against 150), so a course that loses its player, by sight or sound, before a route exists tests that latency, not the
sense. From 1d, a course at the shipped budget first has a route, staged by real sight, or built graphs over every field
box its goals centre, the same for the navigator and every control; pursuit from cold terrain is its own follow-up (B-4OPG7C7TW2V3CIVT), and the memory and the budget stay
the owner's.

- [x] 1a. **The nav module, proven against movement.**
  - What it builds: `server/src/nav`, over a `Solids` reader and movement's collider queries. It holds body classes,
    a chunk's graph for a class (anchors, directed transitions, cross-face edges), the flow field built backwards
    under a work budget from a goal snapshot, the bucket queue, and `NavSizing`, all in fixed slabs. No regions yet.
  - The proof against movement comes first, before the graph layout is fixed. Zombie-sized fixtures: a floor,
    one-block rises, two-block walls, doorways one and two voxels wide, corners, and whole-block staircases up and
    down, straight and turning (stair blocks' fixtures went with them to B-M2JZ2DIJE4SPQOWB). On each fixture, every admitted edge is walked by
    `movement::step` anchor to anchor, and every refused straight edge is not.
  - Field tests:
    - an asymmetric drop: followed down, never offered up;
    - unequal costs: the cheaper route is taken where the shorter one costs more;
    - a goal that moves every tick under a small budget: a field still completes every build's length;
    - the same field over two builds, and over budget splits.
  - Sizing tests: a saturated legal fixture fits its slabs, and a world past a bound is refused at load, never
    grown.
  - Evidence: the tests; the footprint per place, field and queue at the content's defaults.
- [x] 1b. **Pursuit in the sim, to remembered places.** Merged.
  - Corner anchors (DESIGN.md, Cells and transitions; the owner ruled keep-real-body): a class takes the corner or
    the centre lattice from its box at load, one anchor function places a cell for `scan`, `transition` and
    steering, and a goal place or a pursuer's cell is looked up among the four corners of its column, nearest first.
    1a's 4 cells a column and its sizing stay, with no offset byte. 1a's movement proof is rerun over them, its
    fixtures re-baselined: the doorway test (a gap of one has no cell, two a lane at z = 7.5 m, three two lanes), the
    walk through a gap of two (the old test of what the graph lacked, flipped), the drop fixture's anchor, a staircase
    two voxels wide, and a test that every standing place sampled has a cell at a corner of its column. A route only
    a variable offset admits, if the proof finds one, stops the work (DESIGN.md, Alternatives).
  - Content: the `navigation` entry (requires `hunt`; its values in content with validation), `capacity.nav_fields`
    (required where a kind navigates), the two test kinds, and zombie_1 navigating.
  - The hunt's knowledge, for every hunting kind: a target and a remembered place, set each tick it sees the target,
    never an unseen player's position; `give_up_s` counts ticks without news.
  - Graph slots per residency place and class. Field slots per class keyed by goal cell (DESIGN.md, Flow fields per
    remembered place): a request resolved against complete slots, then the build in progress, then the wanted-goal
    table; the build's cohort adopting its field on completion while keeping its latest goal as the next request;
    placing by the four rules (a dirty slot's rebuild replaces it, a free slot, a slot all of whose followers are in
    the cohort, else the saturated release-and-steer, counted); a slot released when its last follower moves on or
    gives up.
  - The tick hook before `step_mobs`.
  - Invalidation, all of it:
    - an edit's footprint across corners and layers;
    - place reuse and arrival, through `Residency::hold`;
    - dirty fields, both complete and in progress.
  - The pursuer:
    - picks the next cell by edge cost plus remaining cost, and takes a step only if the current graph has that
      edge;
    - falls back to steering, with the case counted.
  - The counters in the stats; `NavSizing` in `Sim::new` and `Sim::heap_bytes`; the tick code under the determinism
    guard.
  - Arena tests:
    - the wall course across a chunk boundary, the player last seen beyond a two-block wall and the way round
      through a two-voxel doorway: the navigator arrives within the bound, and the steerer does not;
    - the same course twice gives the same ticks;
    - a player who moves on while out of sight: the pursuer's goal stays the last-seen place, and it reaches that
      place, stands, and forgets at `give_up_s` within a tick, its slot released (the adapted
      `hunt_walks_to_last_seen_stands_and_forgets_after_give_up`, which also runs for the steerer);
    - two pursuers that see the player on the same tick follow one field; two that lost sight at different cells
      follow two;
    - late sharing: a pursuer that perceives a goal whose field is complete follows that slot in the next nav phase,
      with no build; one whose goal is being built joins its cohort and adopts it on completion;
    - a continuously moving visible player, with a build budget small enough that the player's cell changes several
      times during each build: the pursuers adopt each completed build (routes adopted counted, at least one per
      build's length), and their distance along the route to the player falls between adoptions; with one slot the
      route moves A to B by replacement, never stuck on A;
    - with `capacity.nav_fields` = 1, the sole slot made dirty by an edit is rebuilt in the build slab and replaces
      itself, its follower keeping a route throughout;
    - with `capacity.nav_fields` = 1 and two pursuers wanting different goals, each completion takes the slot, the
      other's route is released and counted, and each pursuer is given a route in turn, in the same ticks on two runs;
    - a place reused for another chunk drops its graphs;
    - an edit above a chunk boundary marks stale a standing cell below it;
    - an edit under a chunk boundary marks stale the source of a maximum drop that lands on it, in the layer over:
      the landing of a drop of the limit removed and restored, the source's edge and the field rebuilt both ways
      (module test `nav/tests/edits.rs`, which holds `edit_region` to every graph an edit can change, and the
      Arena course `removing_and_restoring_the_landing_of_a_maximum_drop…`);
    - an edit during a build restarts it;
    - a player outside the held box gives no route and no stall.
  - `server/tests/allocation.rs`'s steady ticks gain a navigator pursuing round a wall, still allocating nothing.
  - The shared world scenario's hunt phases spawn navigators (`server/tests/support/world.rs`) and report the
    counters.
  - Evidence: the tests; one `mise run deploy U-XFKJDTOISW6S4YUI scenario-world`, with the counters and tick p99
    beside told's baseline (perf).
- [x] 1c. **The tracer's demo.** Played: credible on the clean and impaired links (drive-calls/2026-12-17-review-63,
  doorway-play = credible), as staged; it does not show pursuit that loses sight before a first route
  (B-4OPG7C7TW2V3CIVT).
  - A demo content set whose spawn and placed zombie_1s sit on either side of a generated building's wall, the route
    through its real two-voxel doorway (`core/src/world/worldgen.rs#Building`), on a seed where the wall crosses a
    chunk boundary. Neither the doors nor zombie_1's body change.
  - The course needs no actor inside: the owner walks in through the door and a zombie placed outside follows. A seed
    is searched for (`nav/tests/doorway.rs`); the test may prepare its course with `Server::edit`. A new world-placement
    mechanism comes only if no seed has a door the graph walks through, as a re-scope.
  - The first route over a building outlasts what a zombie remembers, so the course is staged: the zombie stands on the
    door's line facing in and the player stays in its sight until its route is adopted, as `sim::doorway` runs it at the
    shipped budget against a steerer. Graph steps weigh `GRAPH_UNIT` (a tuning weight) and are paid before they run.
  - Client manual: the course, where to stand, and that a zombie goes to where it last saw you.
  - Evidence: the owner plays it on the clean and the impaired demo servers (`drive-calls`).

**Then:**

- [x] 1d. **Hearing, to re-acquire and to wake** (DESIGN.md, Hearing). About one 1a and a fifth: the staging
  reuses the shipped-budget wall course's, and the waking course's warmed graphs are their own setup.
  - Content: the player kind's `noise` entry (`step_min_speed_m_per_s`, `step_radius_m`, `land_radius_m`,
    `build_radius_m`), a hunting kind's `hearing` entry (`range_scale`, requires `hunt`), each value validated
    positive and finite; zombie_1 and both test kinds hear.
  - The noise table, one slot per seat, filled by the players' steps and builds, read by `step_mobs`; a hunting mob
    that sees no player takes a noise only from its target, by generational handle, as its remembered place,
    restarting its count; any other player's noise is ignored; a wandering mob of a hearing kind that sees no player
    takes the noise nearest it within radius × scale, ties by the lower source actor id, and hunts that player from
    the noise's place.
  - Counters: noises made, noises heard, targets re-acquired by hearing, wandering mobs woken by hearing.
  - A test kind `mork.test:deaf_navigator` (kind keys allow no dash): the navigator with no `hearing` entry, the control below. The earlier
    courses' navigators and steerers hear from 1d, so a course where the player's noise would wake a pursuer before
    it sees them is checked to still start from sight, as its criterion says.
  - Tests:
    - module (the noise rule): a step at or above the speed makes a noise of `step_radius_m`, below it none; a landing
      and a build make theirs whatever the speed, a player standing still included; one a tick, the loudest; heard at
      radius × scale, not 1 cm past it;
    - Arena, the hearing course, at the content's budget: the wall course with a second wall beyond it.
      - Staged by sight, as `sim::doorway`'s course is: the player stands in the pursuer's view and perception keeps
        its target and remembered place until its first route is adopted; then the player leaves sight at the
        last-seen place P. Nothing writes the mob's target in the run (`sim::pursuit#wall_course` does, so it is not
        the pattern); the test asserts the turn to unseen as perception made it: on the first unseen tick the target
        is still the player, its remembered place P, and its count of unseen ticks starts. The staging is the same,
        tick for tick, for the hearing navigator and both controls below.
      - Reroutes are field work only. Each new goal centres its own field box on the goal's chunk
        (`nav/routes.rs`, a build's start), and a box's expansion builds any graph it reaches, so graphs along the
        path are not enough. The course lays the staging place, P, every heard place and S in one chunk, so every
        goal's box is the staged route's; where it cannot, a warm-up before the window completes a field for each
        other goal chunk the course uses. Asserted: the chunks of the routes have built graphs (`cells_of`) when the
        player leaves sight, and `stats.nav.graph_units` does not increase from then until the arrival at S.
      - The player walks on and stops at S, beyond the pursuer's reach from P, out of sight from P and from every
        route to P, and seen only from the route that turns off towards the heard places.
      - While the pursuer sees no player, its remembered place moves to each heard noise's place and its count
        restarts on each; it re-acquires by sight before `give_up_s` runs out and arrives within reach of S within
        1.5 × L_h / walk_speed + 2 s of the first tick it hears, L_h the hand-measured route from where it stands then
        to S. The bound includes the reroutes and is not widened for them: if they alone break it, the coder reports
        their ticks to the lead.
      - Controls, on the same player trajectory: the deaf navigator reaches P, does not reach S, and forgets at
        `give_up_s` within a tick; so does the hearing navigator when the player stops out of sight without moving on
        (no noise);
    - identity: a pursuer remembering player A, with a second player B, never seen by it, making a nearer noise in
      earshot: its target and remembered place stay A's and its count runs on; A's noise in the same course moves
      the remembered place and restarts the count;
    - waking, module: a wandering hearing mob 1 cm inside radius × scale of a walking player's step noise is hunting
      that player on the heard tick, its target the player's handle and its remembered place the noise's place; one
      1 cm outside it keeps wandering, as does a deaf one inside it; one that sees a player on that tick takes the
      seen player;
    - waking, one noise: a wandering hearing mob within earshot of a player standing still out of its sight, who
      places one block and makes no other noise: it hears exactly one noise, is hunting on that tick with its
      remembered place the player's position then, and keeps that place until it forgets at `give_up_s` within a
      tick;
    - waking, choice: two walking players in earshot, at 4 m and 5 m, the nearer is taken; at equal distances, the
      lower actor id; the same on two runs;
    - waking, Arena, at the content's budget, on a warmed graph:
      - Warmed: a `mork.test:deaf_navigator` is first staged by sight, as the hearing course stages its pursuer, with
        the player in the chunk the heard places will lie in, then forgets, its field released; deaf, it is not
        woken later. Every heard place lies in that chunk (or a warm-up completes a field for each other goal chunk,
        as in the hearing course), so each goal's box is one already built. Asserted: the chunks of the woken
        navigator's routes have built graphs (`cells_of`) before the first heard tick; the idle navigator holds
        no route on that tick (`route_of`); and `stats.nav.graph_units` does not increase from the first heard tick
        to its arrival. So what is tested is waking and routing to heard places, not a cold first route.
      - If warming needs more than the Arena already gives, the course takes the other condition instead: the player
        keeps walking within earshot until the woken navigator has adopted a route (asserted) before the last noise.
        The manual's waking line then follows that course (below).
      - An idle navigator (no wander, so the hand-measured routes hold; real wander is proven in the open-ground
        fixtures, `wandering_arena`) behind the wall course's wall, never in sight of the player, who walks past the doorway
        within earshot, then walks on out of earshot and stops, silent. It is hunting the player on the first heard
        tick, its remembered place that tick's noise's place; on each later heard tick its place moves to that tick's
        noise's place and its count restarts.
      - After the last heard tick it neither sees nor hears the player: on every later tick its place is the last
        noise's place, never the player's later position; it arrives within `LAST_SEEN_ARRIVAL_M` of that place within
        1.5 × L_n / walk_speed + 2 s of the last heard tick, L_n the hand-measured route from where it stood then,
        laid so the bound falls within `give_up_s`; and it forgets at `give_up_s` after the last heard tick, within a
        tick. The memory clock is unchanged;
    - the allocation test's steady ticks with players walking near a pursuer; no noise type in
      `core/src/protocol.rs` or the save.
  - The demo course and manual gain it, in the conditions the courses demonstrate: once a zombie has a route to you
    (it has followed you through the door), walk away behind the wall and it follows the sound; stand still and it
    gives up. Waking is described by whichever waking course passed: with the warmed graphs, on ground zombies have
    already routed over, walk, land or build near a wandering zombie and it comes to where you last made a noise;
    with the sustained approach, keep walking near a wandering zombie and it follows you to where you last made a
    noise (a single noise is not promised). The manual does not promise more: a zombie that loses you on fresh ground
    may stop at a wall and give up (B-4OPG7C7TW2V3CIVT).
  - Evidence: the tests; the owner plays it with 4b's course, or sooner if a play is already due.

- [x] 2. **Whole-block staircases.** Courses up and down a staircase of whole-block steps that turns away from the
  player, and the drop limit (a pursuer does not route off a drop past it). Tests: Arena courses with navigator and
  steerer (`sim/staircase.rs`; the graph already admitted these edges, so the step is the courses).
  Evidence: the tests.
- 3a. Stair blocks in content and movement: moved to B-M2JZ2DIJE4SPQOWB (owner, drive-calls/2026-12-17-stair-blocks).
- 3b. Stair blocks' mesh: moved to B-M2JZ2DIJE4SPQOWB.
- 3c. Stair blocks' gate and courses: moved to B-M2JZ2DIJE4SPQOWB.

**4a. Replanning.** One step, 4a-i: replanning proved with what 1b already has. Regions and portals, planned here as
4a-ii and 4a-iii, moved to horde's slice 5 with their first consumer (owner, drive-calls/2026-12-17-flow-regions,
slice-5); nothing in 4a-i or 4b depends on them. File and line citations are at 399b7b49.

*What 1b already does on an edit* (the base the design stands on, read from the code):
- An edit, a player's build (`step_player`) or the desk's (`take_operator_requests`), runs `Sim::edit`
  (`server/src/sim.rs:1034`), which calls `Routes::edited` (`sim.rs:1049`) before `step_navigation` in the same tick
  (`sim.rs:639-645`), so the invalidation is seen on the edit's own tick.
- `Routes::edited` marks, for each class, the places `edit_region` names (`nav/routes.rs:477`: two voxels across, six
  below, five above for zombie_1): a built graph there goes back to building if a field or the build covers it, and
  is dropped if none does; every slot whose box meets them is dirty from that tick; a running build over them
  restarts (`routes.rs:559-587`, `626-634`).
- Stale graphs are rebuilt first, from the tick's budget (`routes.rs:666`); a dirty, followed slot is the next build
  when it went dirty no later than the oldest wanted goal (`routes.rs:810-835`); its rebuild replaces it in one step
  (`routes.rs:679-719`). Meanwhile the slot is followed, and a step is taken only along an edge the graph has now
  (`routes.rs:439-461`); a pursuer whose own place is being rebuilt has no cell and steers straight, counted
  (`routes.rs:420-424`, `sim.rs:1770-1772`).
- The scheduler (`routes.rs:252-269`, `616-639`): one budget a tick shared by the classes from a class that turns
  each tick; in a class, stale graphs first, then placing, then at most one build started and advanced. A build that
  finishes mid-tick is placed the next tick, and what is left of its budget goes to no other build that tick
  (`routes.rs:765-778`, `679-719`). A build the world changes under restarts from nothing (`routes.rs:626-634`).
- A goal in a component the cohort cannot reach still completes and is adopted; the pursuer's heading is then Lost,
  as its cell's cost is `UNREACHED` (`routes.rs:417-426`). Only a goal with no cell ends a build early, with its
  cohort and slot (`routes.rs:779-801`).

So replanning exists: what 4a owes is the proof that it lands within the bound at the shipped budget, and a tick bound stated for the conditions it is proved under.

*The tick bound of a replan, and where it holds.* It holds only on an isolated course: one body class, residency
stable, one followed slot, no build running and no wanted goal at the edit's tick t, every graph the rebuild can
request built apart from the edited places', and no further edit until adoption.

*Which graphs a rebuild can request.* A build calls `ensure` for the goal's place (`field.rs:330-337`) and, for each
cell it settles, for the places of that cell's predecessor column in the three chunk layers, only where they are in
its box and held (`field.rs:382-402`); nothing else builds a graph from the field's budget. So the set depends on
which cells settle, which is known only by running the build. A warm-up navigator's build of the same goal builds
the set its own settled cells request, which need not be the rebuild's after the edit. The course therefore warms a
superset explicitly: every held place of the field's box (the box `start_build` centres on the goal's chunk,
`routes.rs:839-842`) is built before the course runs, and asserted built at t but for the edited places. Then no
`ensure` the rebuild makes spends units, except on an edited place, which the graph term below already counts.

There the dirty slot's rebuild starts on t (the edit runs before
`step_navigation` in the tick, `sim.rs:627-651`), every unit of each tick goes to the stale graphs and then that
build, and the rebuilt field is adopted on the tick after the build finishes: adoption no later than
`t + ceil(W_ceiling / nav_work_per_tick)`. W_ceiling is the sum, in work units:
- of the graphs the edit makes stale: each place `edit_region` marks (`routes.rs:477`; for zombie_1, two voxels
  across, six below, five above) costs at most `(COLUMNS + c × 8) × GRAPH_UNIT` (`nav/graph.rs:196-244` charges
  `GRAPH_UNIT` a column scanned and an edge tested), c being the cells the place can hold: `cells_per_place` (1,024
  for zombie_1, 540,672 units) for a place the course does not lay whole, and the count its laying gives for one it
  does (a place laid as floor and a wall has at most two cells a column, floor and wall top: 278,528 units);
- of the rebuild itself: 8 units for each cell it can settle (`nav/field.rs:405-409`), at most
  `box_places × cells_per_place × 8`.

For the 4a-i course at the shipped content (`content/local/server.ts`: `tick_hz` 30, `nav_field_box` [5, 5, 5],
`nav_work_per_tick` 12,000):
- the edited places: the block sits at layer 2 over the floor (y 66); `edit_region` spans y 60 to 71, chunk layers 3
  and 4, and x two voxels either side, across the chunk face the wall stands on; the course keeps A at least two
  voxels from a z face, so one chunk in z: 2 × 1 × 2 = 4 places;
- their graphs: the two of chunk layer 4, laid as floor, pen and air, at most two cells a column, 278,528 units each;
  the two of chunk layer 3, laid solid stone, no cell, `COLUMNS × GRAPH_UNIT` = 16,384 each; 589,824 in all;
- the rebuild: 8 × 125 places × 1,024 cells = 1,024,000;
- W_ceiling = 1,613,824 units; 1,613,824 / 12,000 = 134.5, so adoption by t + 135 ticks, 4.5 s at 30 Hz.
The arrival bound's slack over the walk is 0.5 × L / walk_speed + 2 s, which on a short detour is less than 4.5 s.
So adoption within its ceiling does not imply arrival within the bound; each is asserted on its own.

Elsewhere no bound is promised. Other classes take turns of the budget, an older wanted goal or older dirty slot is
served first (`routes.rs:810-835`), every further edit under a running build restarts it, and a rebuild that reaches a
place with no graph builds it from the same budget, which is cold-start pursuit (B-4OPG7C7TW2V3CIVT). The scaling
gate with an edit burst (P256) is slice 5's, and its counters (`builds_restarted` among them) are where load shows.
The course's actual W and ticks are printed beside its ceiling; the ceiling is not tuned to them. Unmeasured: whether
adoption within the ceiling leaves the arrival inside 1.5 × L / walk_speed + 2 s; if it does not, the course shows it
(below), and the remedy, rebuilding only the edited columns of a place rather than all 256, is raised to the lead
with the figures as its own step (an incremental graph rebuild, not planned here).

- [x] 4a-i. **Replanning proved at the shipped budget.** No new mechanism unless the course finds one missing: the
  positive course is a regression proof of 1b as built, expected to pass on it; what it guards against is told apart
  by the assertions and controls below.
  - The course (`server/src/sim/replan.rs`, Arena, at the content's budget, with `mork.test:deaf_navigator` so that
    the target's build noise does not move the goal; sight beats hearing anyway while the player is seen,
    `DESIGN.md` Hearing):
    - A pen round the player P: walls two thick and four high, at least two columns inside the Arena's laid floor on
      every side, one of its walls on a chunk boundary. In that wall, gap A two voxels wide on the pursuer's line to
      P, and gap B two voxels wide about seven voxels along it; the pen has no other opening. The places the edit's
      region marks are laid whole by the course (chunk layer 3 solid stone; chunk layer 4 the floor, the pen and air
      to the place's top), so their cell counts, and W_ceiling, are known before the run.
    - Warmed graphs, explicitly: before the pursuer is spawned, a test-only `Routes::warm_box(kind, goal position)`
      builds the graph of every held place of the box a build for that goal would cover, unbudgeted and outside the
      tick (the superset of what the rebuild can request, above). Asserted at the edit's tick, the bound's
      conditions: every held place of the box built but the edited ones, no build running, no goal wanted, one slot
      followed.
    - Staged by real sight, nothing written to the target: P stands inside the pen beyond A, in the pursuer's view
      through A, and stays still and in view through A's upper voxels for the whole course until the pursuer goes
      round; the pursuer adopts its route (asserted: `route_of` set, its goal P's cell) and walks towards A on it.
    - The edit, when the pursuer is within 2 m of A's lane (a 0.7 m box spans both columns of a two-voxel gap, so one
      block closes it): one block at body height (layer 2 over the floor) in one of A's columns, leaving the upper
      voxels open so P stays seen.
      - Variant 1, a player's build: P places it by its build input (`Build::Place`, driven as `sim/hearing.rs`
        drives a player), from where it stands, which the course lays within its reach (`core/src/build.rs#reaches`).
      - Variant 2, the desk's: `Request::Edit` of the same voxel through the desk's queue
        (`desk.rs#enqueue_batch_for_test`), on the same tick.
    - W_ceiling and its tick ceiling are computed in the test from constants and the course's laying (the formula
      above: `COLUMNS`, `GRAPH_UNIT`, the hand count of the edited places and their cells, the box's places and
      `cells_per_place`, the content's budget), before the course runs; nothing in it is read from a run.
    - Asserted in both variants, each on its own:
      - adoption: the rebuilt field adopted (`builds_completed` and `routes_adopted` up by one from the edit's tick)
        no later than the tick ceiling, and `graphs_rebuilt` up by at least one and at most the hand count;
      - the stale field gone: at the first tick after adoption, the route's cost at the cell beside A on the
        pursuer's side (a test-only `Routes::cost_at(id, position)`, reading the pursuer's route's field) is above
        its value before the edit;
      - arrival within reach of P within 1.5 × L / walk_speed + 2 s of the edit's tick, L the hand-measured polyline
        from where the pursuer stands at that tick through B's lane to within reach of P, its points a body's half
        width (0.7 voxel) clear of each corner (as step 2's courses); it passes B, never A;
      - the same ticks on two runs.
    - Printed: the edit-to-adoption ticks beside the tick ceiling, W split into graph and field units beside
      W_ceiling, and the pursuer's route-less ticks in between.
    - Controls, on the same staging and edit, each telling one fault apart:
      - steering only: the steerer (`mork.test:steerer`) is not within reach of P by the bound;
      - sealed: the same pen with B closed before the course starts. Disconnected by construction: after the edit no
        opening of the pen is two voxels wide at body height (the corner lattice leaves one-voxel gaps closed, 1b's
        doorway proofs), its floor is one stone slab, and its walls, four high, stand two columns clear of anything
        higher, so no edge enters it. Asserted: the rebuild is adopted within the tick ceiling, `cost_at` at the
        pursuer's cell is `UNREACHED` from then on, every tick it hunts after adoption counts a pursuit without a
        route (`pursuits_without_route`), and it is never within reach of P by the course's bound nor for give_up_s after it (P stays seen, so the
        hunt does not end of itself). Not
        asserted: `route_of == None`, which 1b does not do for a reachable-looking goal (the region prepass carried
        to slice 5 would add it);
      - disabled invalidation and stale-field use, which the positive course tells apart from each other: with no
        invalidation, `graphs_rebuilt` and `builds_completed` stay flat after the edit; with invalidation but the old
        field kept, they rise and `cost_at` beside A does not.
  - `server/tests/allocation.rs`'s hunt lifecycle (`allocation.rs:669-742`), edit-specific and inside the counted
    window, the navigator's route established before the timed steering hunter starts. Why: today both spawn
    together (`allocation.rs:689-695`), and the hunter closes 1.5 m in about 23 ticks at 30 Hz and 2 m/s, while even
    two floor graphs cost 294,912 units, more than 24 ticks at 12,000, so no edit placed inside the hunter's staging
    can follow the navigator's first adoption. The new order, c0 standing still throughout:
    1. Spawn the navigator alone (as now, facing c0); wait until it sees c0 and its first route is adopted
       (`routes_adopted` up from the snapshot before it, `nav_before`). This first route is cold-start pursuit
       (B-4OPG7C7TW2V3CIVT), bounded only by the hang guard (60 s, `test-support/src/wall.rs:15`); the lifecycle
       already completes it today, but not within one wait, so this wait's length is unmeasured and the guard firing
       would disprove it.
    2. Take a `NavStats` snapshot; have the operator's desk change one voxel of the pad's own stone, at least two
       voxels from any chunk face, to another solid block of the content (laid as the pad is,
       `allocation.rs:756-766`), acknowledged by the desk's reply as changed. Solid for solid: the edited places'
       graphs are rebuilt with the same cells and edges, so the rebuild settles the same cells as the first build and
       requests only graphs that build already built, and the edited places.
    3. Wait for `graphs_rebuilt`, `builds_completed` and `routes_adopted` up from the snapshot, the navigator's goal
       unchanged, bounded by the hang guard only. No tick ceiling is asserted here: `NavStats::tick` counts skipped
       periods, and the desk and the observer sample apart from the sim, so a correct rebuild could fail one on a
       slow host (overarching review 66, finding 4). The computed work and adoption ceilings (135 ticks) belong to
       the controlled Arena course alone; a live ceiling would have to come from sim-owned edit and adoption
       boundaries in executed navigation advances.
    4. Only then spawn the steering hunter, and run steps 1 to 4 of the lifecycle unchanged; the final check of
       builds and adoptions against `nav_before` stays.
    The sim and generation threads allocate nothing through all of it, as the window already asserts.
  - Evidence: the tests, with the printed replan figures beside their ceilings; the suite time (unmeasured, the build
    host).
- 4a-ii. Regions in the graph, and 4a-iii, a build's region prepass: moved to horde's slice 5 (tiers) with their
  text and their open findings (owner, drive-calls/2026-12-17-flow-regions, slice-5), to ship with their first
  consumer there (horde PLAN.md, section 5, "Carried from flow").

- [x] 4b. **The pack and the course.** Played: as described, clean and impaired (play/demo-pack, 2026-12-18).
  - Separation with its grid and candidate cap (built).
  - The demo course gains a staircase of whole blocks and a pack of eight zombie_1. Content places mobs and no
    blocks, so the pack is the `demo-pack` set and the staircase is the player's to build (README) (built).
  - Tests:
    - Arena: eight navigators over the wall course; every member arrives within the bound. Separation is judged over
      the window from the start tick to the last arrival, per pair, over the ticks both pursue;
    - a pack in one bucket reads at most mobs × candidates;
    - the allocation test with the pack;
    - the world scenario's hunt phases with navigators separating.
  - **The squeeze** (DESIGN.md, Squeeze at a narrow passage), built in this order, each task with its tests and in its
    own commit; citations are at 7ec72f1e. The Arena course (task 5) is judged by the criterion's proposed wording
    (STATE.md, Next) and stays ignored until the owner rules on it.
    1. *Narrow cells.* `Cell::narrow`: none of the mask's diagonal bits (from `STRAIGHT` on) and not all of its
       straight ones (`server/src/nav/graph.rs:41-60`; `server/src/nav.rs:52-58`; a diagonal needs both straights
       round it, `graph.rs:358`, and no sample lifting past the step, `graph.rs:378-382`). Module test in `nav/tests`
       on 1a's proof fixtures (`nav/tests/proof.rs:167-200`, a wall one voxel thick at x = 15): the two-voxel doorway
       has exactly two narrow cells, on its lane at the corners x = 15 and 16 whose footprints take the wall's
       column, and none elsewhere; the one- and three-voxel doorways, the floor, the pillar and the inside corner
       have none. New fixtures: a corridor two voxels wide between two walls, narrow along its whole length; the
       diagonal zigzag, a flat strip of clear columns with -1 <= x - z <= 2 walled on both sides, whose cells
       (anchors at x - z = 0 and 1) are each narrow, though each keeps a straight exit on each axis; the double lift
       (`proof.rs:371-385`, a block at (11, 10) and a stack of two at (11, 11) about the corner (10, 10)), whose cell
       loses one diagonal and is not narrow; and that fixture mirrored about the corner, a block in each of the four
       straight neighbour columns beyond the footprint and a stack of two in each of the four diagonal ones, whose
       cell is asserted first to keep all four straight edges and lose all four diagonals, then not narrow (the
       stepped basin, DESIGN.md). The staircases of `proof.rs:290-307` have their narrow cells listed in the test's
       output and in Evidence.
    2. *Content.* `squeeze_cells: u8` in `NavigationContent` (`core/src/content/actors.rs:121-129`), into the
       identity bytes beside the other navigation values (`actors.rs:219-229`), bounded at load by
       `MAX_SQUEEZE_CELLS` = 8 beside `MAX_SEPARATION_CANDIDATES` (`core/src/content/actors/validate.rs:69-81`),
       0 allowed (only a narrow cell itself gives way); the TypeScript type. Every literal of the navigation entry
       gains it, at 2: zombie_1's (`content/packs/mork.bestiary.ts:59-68`), the test kinds' own `navigation`
       constant (`content/packs/mork.test.ts:59-68`, which the deaf navigator and the navigator take as it is and the
       unseparated navigator spreads with its weight set to 0, `mork.test.ts:135-143`, so the one constant covers
       all three), and both Rust literals of `NavigationContent` in `server/src/nav/tests/separation.rs`, the
       `spacing()` fixture (:14-25) and the overflow test's own at the content's least spacing (:115-126). The shipped
       and the tested settings stay equal: the sweep (task 6) changes them together or not at all. Tests: the bound
       accepted, one over refused, naming the kind; the identity test's structural sources where they list the
       navigation values.
    3. *The look-ahead.* One descent function, the neighbour a cell's field falls to along an edge the graph has,
       taken out of `Routes::read_heading` (`server/src/nav/routes.rs:493-542`) and used by it and by a look-ahead
       that reads the pursuer's own cell and follows the descent for up to `squeeze_cells` cells more, true at the
       first narrow cell. `Routes::heading` (`routes.rs:485`) is given the mob's kind, as `separated` is, and writes
       the tick into a new `Pursuer` stamp (`routes.rs:170-197`) when the look-ahead is true; `routed`
       (`server/src/sim.rs:1788-1800`) passes the kind. A `#[cfg(test)]` accessor beside `cost_at` (`routes.rs:395`)
       answers whether a pursuer's bound stamp is the current tick. Module test over the two-voxel doorway fixture with a
       field built to a goal beyond the wall (`nav/tests/fields.rs`'s helpers): from the cells two before the lane's
       first narrow cell the look-ahead is true at 2 and false at 1, on a narrow cell true at 0, and from the first
       cell past the last narrow cell false at every lead up to `MAX_SQUEEZE_CELLS`; the same answers on a rerun.
    4. *Giving way.* `Routes::separated` (`routes.rs:273-282`) computes the push as now (`Crowd::push`,
       `server/src/nav/separation.rs:132-168`, reads counted); if the pursuer's stamp is the current tick and the
       push is not nothing, it returns the wish unchanged, writes the tick into the pursuer's spared stamp (DESIGN.md,
       State) and counts one in `NavStats::separation_spared`, beside
       `separation_candidates` (`server/src/stats.rs:85-87`, its line at `stats.rs:304-321`), and the world scenario
       reports it per tick beside `separation_candidates_per_tick` (`server/tests/support/world.rs:1474-1475`).
       Module test, a `Routes` over the doorway fixture or the narrowest seam that holds it: a congested pursuer's
       move is its wish and counts, one bound for the passage with no one in reach counts nothing, one not bound is
       pushed as `joined` gives; reads stay at most pursuers × candidates. A `#[cfg(test)]` accessor answers, for a
       pursuer, whether its spared stamp is the current tick and, if so, the crowd's place it was pushed from
       (`separation.rs:66`, `Crowd::places`, kept until the next gathering).
    5. *The Arena course* (`server/src/sim/pack.rs`), by the proposed criterion (STATE.md, Next):
       - the cluster's pitch is the content's `separation_m` (`pack.rs:37`, now 0.4 m), its columns where they are
         (from 8 voxels west of the wall, `pack.rs:42,130`, which is as far as the arena's 33-voxel floor reaches,
         `sim.rs:2845-2853`, from a boundary up to 8 voxels off its centre, `pursuit.rs:56-59`), and its rows moved
         aside from the player's line to z = -2.0 and -1.5 m (now 0 and 0.4, `pack.rs:133-135`), away from the gap,
         so no member starts in the door zone and each walks at least 1.75 m across before it can enter it. The
         cluster's middle moves, and L with it (`pack.rs:143-155`), so the bound is recomputed by `route_m` from the
         new middle and printed: about 189 ticks by hand (L about 8.6 m), against 168 for the old start, which is
         not carried over;
       - the door zone, a box of test constants from the walls (`route_m`'s faces and lane, `pack.rs:114-122`):
         centres from 2.0 m before the wall's west face to one voxel past its east face, and within 2.0 m of the
         lane's line (the gap's middle) in z. 2.0 m is the squeeze's per-axis reach at the sweep's widest
         `squeeze_cells`, 3 (DESIGN.md, Where it reaches), and holds the queue the attempt saw, 0.3 to 1.0 m behind
         the pair flush to the wall (STATE.md, Evidence, squeeze); the far edge holds a body on the passage's last
         narrow cell. Relative to the east wall column's middle, x from -2.75 to 0.75 m and z from 0.25 to 4.25 m;
       - spacing, by the end-of-tick places, as the course samples them after `step_tick` (`pack.rs:169-192`): a
         pair's tick is counted only when both pursue and neither stands in the door zone; the course also counts,
         unasserted, the ticks under `adopt-strict`'s rule (exempt only while both stand in it) and prints that share
         beside the asserted one, so the sheet's two adopt options are told apart by a measurement; the spread check
         counts the ticks after both members have left the door zone east, to the window's end;
       - the give-way, by the start-of-tick places: each tick, each member whose spared stamp is current (task 4's
         accessor) gave way, and the place its push was read from is in the door zone; the members that gave way that
         tick sum to the tick's rise in `separation_spared`, so the observation and the counter agree; and,
         separately, every member whose bound stamp is current stood (by its crowd place) in the door zone.
       - Asserted: every member within the recomputed bound; the counted share and the spread share each at most
         0.10; every pair counted on at least 10 ticks (a metre's walk at 3 m/s and 30 Hz) before either member
         first enters the door zone, so the approach is checked for every pair, and on at least one tick of the
         spread; both confinements and the reconciliation; at least one give-way over the course (the squeeze ran);
         reads within pursuers × candidates; the same arrival ticks and shares on a second run. Printed: arrivals
         and the bound, both worst pairs, the strict rule's share, each pair's ticks before the zone, the share of
         pair-ticks the door zone exempted, the give-ways.
       - The controls: the unpushed pack, started at the same pitch, is required to exceed 0.10 on the counted ticks
         and to read nobody (asserted: a required result, not yet measured; should it not, the exemption and not the
         push would be what passes, and the course is reported, not shipped); the steerer pack stalls.
       - Unignore once the owner has ruled; until then the test runs ignored and its figures go in Evidence.
    6. *Robustness*, a sweep not committed, in Evidence: the grid `squeeze_cells` 1, 2, 3 by `separation_weight` 3,
       4, 5, 6, every cell of it run, each row the last arrival against the bound, both worst shares, the exempt
       share, and both confinements held or not; a setting passes when the course's every assertion holds. A
       setting's neighbours are the settings one step from it along each axis of the grid, so an interior setting
       has four. The shipped setting (2, 4) is interior; it ships only if it passes and all four neighbours pass. A
       setting on the grid's edge, or with a failing neighbour, is reported, not shipped; another interior setting
       whose four neighbours all pass may be proposed in its place, changing zombie_1, the test kinds and the Rust
       fixture together (task 2).
    7. *Docs.* The module docs of `separation.rs` and `pack.rs`, and the README's `demo-pack` entry where it says
       how the pack behaves at a door.
  - Evidence: the tests; one `mise run deploy U-XFKJDTOISW6S4YUI scenario-world` (perf); the owner plays the course on
    the clean and impaired demo servers.

## Children
None planned: the steps are this slice's tasks, taken in order by the frontier slot.

## Verification
- Control and Courses: the Arena courses of 1b and 2, each with navigator and steerer, arrival against the bound
  from the hand-measured L.
- Replanning: 4a-i's Arena course and its controls, adoption within the course's tick ceiling apart from arrival
  within the bound; the live allocation scenario requires only a rebuild, a completion and an adoption after its
  baseline.
- Hearing: 1d's module and Arena tests; the owner's play.
- Separation: 4b's Arena pack.
- Data: 1a's sizing tests; the footprint at freeze from `NavSizing`; `server/tests/allocation.rs` in 1b, 1d, 4a and 4b; no
  nav or noise type in `core/src/protocol.rs` or the save.
- Cost: 1a's budget tests and 4b's separation bound; the counters and tick p99 of the two scenario-world runs in
  Evidence.
- Play: the owner's plays after 1c and 4b, recorded in drive-calls.
