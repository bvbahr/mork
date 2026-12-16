# Plan

## Steps
Tests follow AGENTS.md's "Adding a test": a module test first; a server only where the shared world scenario already
runs one. The courses are module tests on the sim's `Arena` (`server/src/sim.rs`, its tests), which lays blocks by
`Sim::edit` and steps ticks with no network; it gains walls and staircases. No new server test is planned.

**Courses.** Each course is laid in the Arena with its route length L measured by hand in the test (a polyline along
the course, not read from the nav), and states:
- the start tick, the tick the player leaves the pursuer's sight;
- where the pursuer regains sight, reached before `hunt.give_up_s` runs out at walk speed;
- the bound, 1.5 × L / walk_speed + 2 s from the start tick.

It runs twice, with `mork.test:navigator` and with `mork.test:steerer`. Both take zombie_1's habitus, sight and hunt
and differ only in the `navigation` entry. The existing `mork.test:hunter` keeps its tests.

**Tracer (1a to 1c):** one wall course across a chunk boundary, no stairs, playable on the demo. About seven working
days.

- [ ] 1a. **The nav module, proven against movement.**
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
- [ ] 1b. **Pursuit in the sim.** Waits on the owner's answer to STATE.md's question 2. 1a does not.
  - Content: the `navigation` entry (requires `hunt`; its values in content with validation), the two test kinds,
    and zombie_1 navigating.
  - The hunt's target knowledge as the owner rules it, for every hunting kind.
  - Graph slots per residency place and class, and fields per pursued seat.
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
    - the wall course across a chunk boundary: the navigator arrives within the bound, and the steerer does not;
    - the same course twice gives the same ticks;
    - the unseen-target rule and its expiry, apart from routing (the adapted
      `hunt_walks_to_last_seen_stands_and_forgets_after_give_up`);
    - a place reused for another chunk drops its graphs;
    - an edit above a chunk boundary marks stale a standing cell below it;
    - an edit during a build restarts it;
    - a player outside the held box gives no route and no stall.
  - `server/tests/allocation.rs`'s steady ticks gain a navigator pursuing round a wall, still allocating nothing.
  - The shared world scenario's hunt phases spawn navigators (`server/tests/support/world.rs`) and report the
    counters.
  - Evidence: the tests; one `mise run deploy U-XFKJDTOISW6S4YUI scenario-world`, with the counters and tick p99
    beside told's baseline (perf).
- [ ] 1c. **The tracer's demo.**
  - A demo content set whose spawn and placed zombie_1s sit on either side of a generated building's wall, the route
    through its doorway (`core/src/world/worldgen.rs#Building`), on a seed where the wall crosses a chunk boundary.
  - If no seed gives a repeatable course, prepare it with edits through the server's existing edit path
    (`server/src/server.rs#edit`). A new world-placement mechanism comes only if neither works, as a re-scope.
  - Client manual: the course, and where to stand.
  - Evidence: the owner plays it on the clean and the impaired demo servers (`drive-calls`).

**Then:**

- [ ] 2. **Whole-block staircases.** Courses up and down a staircase of whole-block steps that turns away from the
  player, and the drop limit (a pursuer does not route off a drop past it). Tests: Arena courses with navigator and
  steerer.
  Evidence: the tests.
- [ ] 3a. **Stair blocks in content and movement, behind the gate.**
  - First, the geometry and quad contracts, agreed with slice/ramps before either side implements its part (DESIGN
    Stair blocks).
  - Then:
    - `shape` in block content, refused by validation outside fixtures until 3c;
    - the four facings expanded at load, and `MorkBlock`'s shape across the C API;
    - `Solids` answering shapes, the collider's boxes, `stand`, `overlaps_solid`, `jump_clears_step`, and every
      `Solids` implementer;
    - build's aim, and the rule against placing where an actor stands.
  - Tests:
    - movement's module tests: a walk up and down a stair of each facing, a slide stopping at the upper box's face,
      a jump onto one;
    - content's: a stair that is opaque or not solid is refused, and a stair outside fixtures is refused;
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
- Separation: 4b's Arena pack.
- Data: 1a's sizing tests; the footprint at freeze from `NavSizing`; `server/tests/allocation.rs` in 1b and 4b; no nav
  type in `core/src/protocol.rs` or the save.
- Cost: 1a's budget tests and 4b's separation bound; the counters and tick p99 of the two scenario-world runs in
  Evidence.
- Play: the owner's plays after 1c and 4b, recorded in drive-calls.
