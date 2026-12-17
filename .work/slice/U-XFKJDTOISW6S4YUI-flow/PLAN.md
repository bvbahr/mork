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
    down, straight and turning. Stair blocks join in 3c. On each fixture, every admitted edge is walked by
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
- [ ] 3a. **Stair blocks in content and movement, behind the gate.**
  - First, the geometry and quad contracts, agreed with slice/ramps before either side implements its part (DESIGN
    Stair blocks).
  - Then:
    - `shape` in block content, refused by validation outside fixtures until 3c;
    - the four facings expanded at load, and `MorkBlock`'s shape across the C API;
    - `Solids` answering shapes, the collider's boxes, `stand`, `overlaps_solid`, `jump_clears_step`, and every
      `Solids` implementer;
    - build's aim, and the rule against placing where an actor stands;
    - a player's place naming a stair id refused (content-only, the owner).
  - Tests:
    - movement's module tests: a walk up and down a stair of each facing, a slide stopping at the upper box's face,
      a jump onto one;
    - content's: a stair that is opaque or not solid is refused, and a stair outside fixtures is refused;
    - build's: a place of a stair id is refused as a block no actor places;
    - prediction's (`core/src/predict.rs`): a replica and the server stepping a staircase's inputs with no
      correction;
    - the capi const assertions.
  - Evidence: the tests.
- [ ] 3b. **Stair blocks' mesh, behind the gate.** The agreed quad encoding. The mesher's stair quads, `MAX_QUADS` and
  the workers' scratch. `client/src/terrain.c` reading it, with the Agreements row's test extended
  (`a_quad_keeps_what_it_was_made_of`). Tests: mesh module tests (a stair's quads by facing, a neighbour's face kept
  behind it, a coarse mesh drawing a cube).
  Evidence: the tests; a screenshot of a staircase of each facing, drawn from fixtures.
- [ ] 3c. **Stair blocks, gate opened.**
  - 1a's movement proof extended to stair-block staircases of each facing, up and down; the anchor rule changes here
    if they need it.
  - Arena courses up and down a staircase of stair blocks, with navigator and steerer.
  - The gate opens in the same change, with movement, mesh, prediction and these tests all green.
  - Evidence: the tests.
- [ ] 4a. **Replanning and regions.**
  - Regions and directed portals, with their bound stated in `NavSizing` and the saturated fixture extended. A build's
    region prepass is counted in the work budget.
  - Tests:
    - Arena: a gap in the wall closed as the navigator nears it, by a player's build and by the desk; the navigator
      arrives by the other way within the bound from the edit;
    - nav module tests: a region split and joined, and a one-way link read backwards.
  - Evidence: the tests.
- [ ] 4b. **The pack and the course.**
  - Separation with its grid and candidate cap.
  - The demo course gains a staircase of whole blocks and one of stair blocks, and a pack of eight zombie_1.
  - Tests:
    - Arena: eight navigators over the wall course; every member arrives within the bound. Separation is judged over
      the window from the start tick to the last arrival, per pair, over the ticks both pursue;
    - a pack in one bucket reads at most mobs × candidates;
    - the allocation test with the pack;
    - the world scenario's hunt phases with navigators separating.
  - Evidence: the tests; one `mise run deploy U-XFKJDTOISW6S4YUI scenario-world` (perf); the owner plays the course on
    the clean and impaired demo servers.

## Children
None planned: the steps are this slice's tasks, taken in order by the frontier slot. The contracts in 3a may become a
task shared with slice/ramps if the lead sequences them so.

## Verification
- Stair blocks: 3a's movement, content and prediction tests; 3b's mesh tests and screenshots; 3c's gate; the owner's
  walk in 4b.
- Control and Courses: the Arena courses of 1b, 2 and 3c, each with navigator and steerer, arrival against the bound
  from the hand-measured L.
- Replanning: 4a's Arena course.
- Hearing: 1d's module and Arena tests; the owner's play.
- Separation: 4b's Arena pack.
- Data: 1a's sizing tests; the footprint at freeze from `NavSizing`; `server/tests/allocation.rs` in 1b, 1d and 4b; no
  nav or noise type in `core/src/protocol.rs` or the save.
- Cost: 1a's budget tests and 4b's separation bound; the counters and tick p99 of the two scenario-world runs in
  Evidence.
- Play: the owner's plays after 1c and 4b, recorded in drive-calls.
