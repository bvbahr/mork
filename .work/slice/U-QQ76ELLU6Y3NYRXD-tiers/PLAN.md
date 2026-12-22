# Plan

Sizes are relative effort, step 2 as 1. Every step merges on its own, leaves the game playable and the demo servers able to show it, and is judged for time only on the reference machine. A step's exactness is proved in its module, against the whole computation it replaces. No step adds a test that starts a server: the gates are phases of the measured world scenario.

Steps 1 to 4 and 6 are settled and can be built, step 4 once the owner has accepted its trade. Steps 5 and 7 follow 3 and 4. Step 8 designs the reduced tier, which criterion 2 and the last gates wait for.

## Steps
- [ ] 1. **A goal's cell is found once, and the report says where the tick went** (0.9). DESIGN.md, 1.
  - Why first: about 9 ms of the slowest ticks at the idle clock, for the smallest change. The report comes with it because every later step claims a stage, no two phases compare without the clock, and steps 3 and 5 are judged by first routes.
  - Done when: many pursuers of one place cost one lookup until ground that can change the answer changes; and the report gives, at hunt32 and hunt128, each stage's mean in the ticks at or over the p99 beside its own p99, a fixed spin timed outside the counted CPU, the tick each hunter first has a route, the hunters still without one, the age of routes, and steps without a route apart from stalls (B-IZCKTFB64LTVZQRD asks for these).
  - Tests, in the nav module: 60 pursuers of one place cost one lookup, and of several old places of one player one each; a change far off costs none; `none` becomes an answer when its chunk arrives, and an answer becomes `none` when it leaves; a nearer column that gains a cell, and a lower floor, are taken; over a few hundred random edits and chunks that come and go, the kept answer is the one a fresh lookup finds.
- [x] 2. **Light only as far as it can be seen by** (1). DESIGN.md, 2.
  - Done when: the flood stops at the short reach where no phase's sky floor reaches the threshold, and at today's elsewhere.
  - Tests, in core's perception module, the short flood against the whole one: over random rooms, tunnels and open ground, at each threshold content may set, every body voxel at the threshold or above in either reads the same; **a sky source 14 steps away, floor 4, threshold 4, is still seen by**; a kept body whose sky level changes between phases; carried lights, blocks and sky together; a missing chunk or column is `Unavailable` exactly where it is today.
- [ ] 3. **A field stops at its followers** (0.9). DESIGN.md, 3. After step 1, whose code is the floor it is judged by.
  - Before its code: a review has passed section 3.
  - Before anything changes: today's floor is recorded in STATE.md, by an ignored test of the sim's module that hunts by ticks alone, with no server, network or clock, so that any host gives the same counts. It takes the base set's ground, zombies and budget, and asserts P256's own placement (the milestone's PLAN.md, Workloads and Sites): four sites, two players and 64 hunters at each, within 48 m of its centre on each axis, 66 in any interest. An easier layout would set an easier floor. The hunters stand on the measured world's ring, 3 to 11 m from the middle of their players, who pace as its players do, an input a tick.
    - Eight fresh worlds, the first eight terrain seeds from 1 on where the placement holds, each hunted twice for 1,000 ticks, the second time with every hunter a voxel to the side.
    - Counted for each hunter: the steps that asked for a heading and got none, before its first and in all. A slot held does not count as a route, since its field need not cover the hunter. The floor is the median and the 90th percentile of the first count and the mean of the second, over all the hunts.
    - It judges nothing if one commit gives different counts idle and under load. While the two placements differ by more than 15 steps in any of the three, eight more worlds are added, before the step's code.
    - Sixteen hunts take under six minutes of one core at today's p99 of 20 ms a tick, the ground's making on top, and none of the reference machine's time.
  - Done when: a build ends at its followers and the margin and still restarts on a change under it, the report counts fields that stopped apart from those that ran to their end, and the same hunts are recorded with it. The step is wrong if any of the three is more than 15 steps, half a second, over the floor.
  - Tests, in the nav module:
    - at every covered cell the heading and the look ahead are the whole field's; no tentative cost is ever read, among cells of the very cost it stopped at too;
    - followers on ground with no graph yet, one of them with its nearest column not built, do not make the build run to its end and have a heading once it is placed; so do one who walks on while it runs and one who joins it with a lower id than those found;
    - one on ground that is not held and one outside the box neither hold a build back nor ask for another, and the first has a heading again once its ground is there;
    - an uncovered follower who asks every tick restarts nothing, and its slot is built again once, after the goals that waited before it; many who walk out one after another all get a heading again, with one replacement on its way at a time;
    - one whose goal has moved on marks nothing, and one whose goal's field does not cover it goes on by its old route until one does;
    - one that cannot be reached ends the search once and asks no more until the ground changes.
  - `sim/pursuit.rs#an_edit_during_a_build_restarts_it` stays. `sim/replan.rs` keeps its outcomes and its time ceilings, and the costs it compares have to be covered ones; only its counts of whole boxes change.
- [ ] 4. **Mobs look by the player's id** (1.2). DESIGN.md, 4. After the owner accepts the trade it names; they judge it at close quarters on the demo servers.
  - Before its code: section 4 as settled has passed a review.
  - Done when: a player is lit at most once in four ticks the sim runs, a sight ends with the handle it was of, and `Sim::perception` says which look it answers; the schedule and the total are each proved as DESIGN.md says; the night's checks go by the look's tick, with five looks or more of each target in a hold; and the named suite passes, since it alone runs the shared world's hunts and the night's.
  - Readers that take a remembered sight for a fresh one: in `server/src/sim`, `hearing.rs` (`After::sees`, and the courses' first unseen tick), `pursuit.rs#wall_course` and `#walks_to_last_seen_stands_and_forgets`, `doorway.rs#course`, `staircase.rs#run`, `replan.rs#in_sight`; `sim.rs`'s own hunt tests; `server/tests/allocation.rs#hide_behind_corner` and `#assert_last_seen_arrival_and_stand`. In all of them a fresh sight is told by the verdict's tick, never by a count of 0, and losing and giving up are measured from the first look that failed. The courses' time bounds stay. Two bounds time the look itself and move: the doorway's `FIRST_UNSEEN_TICKS` from 3 to 6, since the failing look comes up to 3 ticks after the wall hides the player; and in allocation the last look that saw and the first that failed go from 1 completed tick apart to 4.
  - Tests, in the sim's module, each with the fault it catches:
    - the schedule as DESIGN.md has it (a look left out that another makes up for in the total), through ticks with an empty mob table, ticks in which every mob stalls and skipped tick numbers, and from `n` = 0 again after a restart (a clock that stops with the mobs, or goes by the tick's number);
    - a player shown for four ticks is noticed from every phase, by every mob in view in the same tick, and one shown for one to three from exactly the phases DESIGN.md says (a stagger by mob);
    - one leaves and another takes the seat at once, or the slot once it is free, and is not hunted unseen (a sight kept by seat or slot);
    - a mob not stepped at a look has no sight and reads `NotEvaluated` until the next, and one that missed only ticks between looks keeps its own (a look credited to a mob that took no part);
    - of two in view the nearer is hunted whichever ids and seats they have, at equal distance the lower id, and a mob that comes nearer to the other between looks turns then (a nearest from the mob's pose at the look, or by seat);
    - of two in different phases the farther is hunted if looked at first, and the nearer from their own look if still in view (a first target kept though a nearer one is seen);
    - a target that slips behind a wall after a look is followed to its one noise through the quiet ticks after, and a silent one only to its pose at the look (a held sight that deafens or takes the place back, a pose read between looks);
    - the count is 1 at the look that fails, and 0 again on a noise (a count that runs under a held sight);
    - a wall put up, or a light put out, just after a look changes the verdict at the next and not before (a kept light that outlives its world);
    - and four that each check target, goal, movement, count and the hearing counters:
      - between two looks at A, a mob hears A elsewhere, turns to the nearer B, and B leaves: it goes to A's pose at the look (a place carried across targets);
      - its target leaves on the tick another player makes the only noise: it stands and hears nothing, and a noise on the next tick wakes it (a waking on the tick a target is let go);
      - its target makes a noise under a held sight: it stops at its reach from the noise's place, and the noise counts as heard and not as a target found again (the look's distance, a wrong counter);
      - its target makes a noise on the tick of a look that sees them: it hears nothing (ears asked beside a fresh sight).
- [ ] 5. **Graphs by the column, and the budget** (1.5). DESIGN.md, 5. After step 3.
  - Done when: a field builds only the columns it asks for, a change marks only those it reaches, `GRAPH_UNIT` is 16, and `nav_work_per_tick` is the least that meets the floor step 3 recorded, 4,000 if it does.
  - Tests, in the nav module: a whole field over columns built as it asks is the field over whole graphs, cell for cell, at budgets that cut a scan at every point of it, over diagonals that cross a chunk's layers; a field that stopped is compared by step 3's rule; after a few hundred edits, some reaching across chunks, a column read is the column built fresh; the sizing test counts the new tables with a saturated fixture, and the allocation test covers them.
- [ ] 6. **A mob steps where its own step's ground is held** (0.7). DESIGN.md, 6. A player sees this one: none freezes at 8 m once the ground has loaded.
  - It promises the steps that are newly safe, and nothing for mobs beyond them.
  - Done when: wanted is position alone, ready is held ground, and the report counts mobs that wait apart from mobs not wanted, with the longest wait.
  - Tests, in residency's module: a reader that records what it is asked stays inside the box for the widest, tallest and fastest kinds, at chunk edges and corners, walking a diagonal, up a ledge, up two at once on a diagonal under a chunk's top, at a jump's probe and apex, in a fall at terminal speed, at a ladder's top; and with a content that allows ramps, the blocks the slope under each farthest read is worked out from lie inside it too. In the sim's: a player who runs at a mob, one who joins beside it, and two from opposite sides; a mob on ground an earlier visitor left held is not stepped while nobody's reach takes it in.
- [ ] 7. **The first gates: R128's tick, and P256 with its burst** (1).
  - P256's placement is asserted as in step 3, and P256 is timed in no other.
  - The burst is the roof phase's volume at its cadence, 4,096 edits at 48 a tick, laid across the routes held at that moment. It goes through the desk as every request does, queued ahead by a few callers that do not wait for one reply before the next request, so that the desk always has a tick's worth. Each tick reports edits attempted, changed and applied, how many crossed a held route, and rebuilds an edit caused apart from the others.
  - A control phase asks as today, a thread for each request in flight. A third edits in every tick. Both are reported and not judged.
  - Done when: both hold 8 ms, and the run shows rebuilds that edits caused on routes in use. If the burst fails, DESIGN.md's kept hash is weighed first, never a budget under step 5's floor.
- [ ] 8. **The reduced tier's design** (0.5 for the design; what it plans is not sized). DESIGN.md, 7. After step 6.
  - Done when: a prototype has priced cleared turns and promotion checks on the ground that section lists, with what would disprove the 1 ms bound written first; the open questions are answered; an independent review passes; and its steps stand here, their tests covering criterion 2's three grounds, a slit, a wall between two places, support taken away, a mob in the air when the last player leaves for good, a build where the mob stands, and more mobs wanted at once than a tick serves, some of which never fit.
- [ ] 9. **The last gates: L512, and R256 concentrated and spread** (0.8). After what step 8 plans, since reduced turns cost the tick and moving mobs cost the downlink.
  - L512 has 528 actor slots. Each site's bounds and the 128 in any interest are asserted; the run shows that reduced mobs took turns and moved, beside promotions moved and held back.
  - R256 is 248 mobs and eight players: concentrated, all of them within 16 m of A and the seven others in A's interest; spread, cell by cell, with the evenness of the placement judged, which `support/world.rs` leaves out today.
  - The milestone's stress, four close groups, is run at the final budget and recorded, not judged, unless the owner makes it a gate.

## Runs on the reference machine
`scenario-world` after steps 2 and 5, and for steps 7 and 9. After 2 and 5 it shows what the prototypes said, by R128 alone; a step that pays less than half of what DESIGN.md's figures promise stops the plan for a look, not a retuning.

## Children
None planned. Steps 1, 3 and 5 touch navigation, 2 and 4 perception, 6 the mobs' ground. Steps 1 and 2 can go side by side, and 6 beside any of them; 3 and 5 follow each other.

## Verification
A gate on the tick's CPU is the standing histogram's p99, which reads the upper bound of its bucket, over 1,000 ticks or more, beside the scenario's standing gates on missed ticks and loads that overrun. The downlink's gate is the one the scenario has: the busiest client's bytes over the phase's wall time, once it has settled.
- **Criterion 1, the tick:** step 7's run for R128 concentrated and P256 with its burst, step 9's for L512 and both again.
- **Criterion 2, the reduced tier:** open until step 8's steps are built; then their module tests and step 9's counts.
- **Criterion 3, position, tick and id only:** the tests of steps 4 and 6, and later step 8's; `server/src/sim.rs#the_same_inputs_give_the_same_actor_states_whatever_the_generation_threads_do`, extended in step 6 with a mob that waits for its ground and one that crosses; `server/tests/allocation.rs#steady_ticks_allocate_nothing_on_the_sim_and_generation_threads`. When a wanted mob's ground arrives is the residency's, as today, and replays with it. Its regions wait on the owner's answer: moved out, the criterion's wording changes with their word; kept, both open findings are resolved before their first step, which follows step 5.
- **Criterion 4, the downlink:** step 9's run, R256 both ways, the busiest client at 500 kbit/s or less.
- **How it plays:** the owner on the demo servers after steps 3, 4 and 6.
- **B-IZCKTFB64LTVZQRD** closes on step 1's report with hunt32 and hunt128 inside the budget after step 5, or what is left of either attributed to a stage.
