# Plan

Sizes are relative effort, step 2 as 1. Every step merges on its own, leaves the game playable and the demo servers able to show it, and is judged for time only on the reference machine. A step's exactness is proved in its module, against the whole computation it replaces, so no step waits on a measured run to be known correct. No step adds a test that starts a server: the gates are phases of the measured world scenario.

## Steps
- [ ] 1. **A goal's cell is found once, and the report says where the tick went** (0.7). DESIGN.md, 1.
  - Why first: 6 to 9 ms of the slowest ticks for the smallest change. The split comes with it because every later step claims a stage, and because no two phases compare without the clock: light, goals, builds, mobs and telling as a p99 each, the tick a hunter first has a route, and a fixed spin a tick, timed outside the counted CPU (B-IZCKTFB64LTVZQRD asks for the first two).
  - Done when: with many pursuers of one player a place is looked up once until ground near it changes; the report carries the split, the spin and the first route at hunt32 and hunt128.
  - Tests, in the nav module: 60 pursuers of one player cost one lookup; a chunk arriving far off costs none; over a few hundred random edits the kept cell is the one a fresh lookup finds, which fails if the region that voids it is too small.
- [ ] 2. **Light only as far as it can be seen by** (1). DESIGN.md, 2.
  - Done when: a flood reaches `MAX_LIGHT - seen_from_level` and no farther, for the world's light and carried lights.
  - Tests, in core's perception module: over random rooms, tunnels and open ground, at each threshold content may set, every voxel of the body reads the same as from the whole flood wherever either is at the threshold or above; a lamp one step inside the reach is seen by and one step outside is not.
- [ ] 3. **Routes come sooner** (0.8). DESIGN.md, 4, its first point. A player sees this one: hunters go round a wall at once on new ground.
  - Done when: a build stops at its followers, looks for each once, and goes on through a change of ground with its field marked to be replaced.
  - Tests, in the nav module: a stopped field gives every follower the heading the whole field gives; a follower that walks out of the settled cells asks again; an edit a tick no longer keeps a field from being finished. `sim/pursuit.rs#an_edit_during_a_build_restarts_it` states today's contract and is replaced by the new one.
- [ ] 4. **Mobs look by the player's seat** (1). DESIGN.md, 3. The owner judges it at close quarters on the demo servers.
  - Done when: at most two of eight players are lit a tick, the light and the verdicts are kept by seat, and hearing is every tick in both tiers.
  - Tests, in the server's mob module: a player shown for four ticks is noticed from every phase of the tick and in every seat, by every mob in sight in the same tick; one shown for three may be missed; a mob between looks walks to the place it saw though the player has moved. Two runs of the same inputs agree.
- [ ] 5. **Graphs by the column, and the budget** (1.3). DESIGN.md, 4, the rest. After step 3, which it needs to pay.
  - Done when: a field builds only the columns it asks for, an edit marks only those it reaches, and `GRAPH_UNIT` and `nav_work_per_tick` are at the owner's answer.
  - Tests, in the nav module: a field over columns built as it asks, at a budget that cuts columns short, is the field over whole graphs; a graph after a few hundred edits is the graph built whole; the sizing test counts the stale bits. The budget and the weights are content's and code's constants, judged by the run and not by a test.
- [ ] 6. **The full tier by position** (0.5). DESIGN.md, 5. A player sees this one: no zombie freezes at 8 m.
  - Done when: a mob is stepped where its own step's chunks are held, and content whose kind sees beyond the full tier is refused at load.
  - Tests, in residency's module: at every place in a chunk, for the widest and the tallest kind, the chunks a step reads are among those the rule asks for (a reader that records what it is asked fails on one missing); the load check refuses a sight a step too long.
- [ ] 7. **The reduced tier and its promotion** (1.5). DESIGN.md, 6. After step 6. A player sees this one: the far horde walks.
  - Done when: criterion 2 holds.
  - Tests, in the tier's module: the criterion's three grounds, a top over a cave, a non-solid opaque top and a gap too low for zombie_1; a mob walking under a roof stays under it; an edit in its way stops it; with no legal place it stays reduced and is counted; not more than the bound are checked in a tick, and which ones follows ids and not table order.
- [ ] 8. **An edit does not hash its chunk again** (0.4). DESIGN.md, 7. Free to go earlier if a full tick of edits needs it.
  - Tests, in core's codec module: after a few hundred random edits the hash carried along is the hash of the chunk; two voxels exchanged change it. The constants the module pins today change with it, and both ends come from one build.
- [ ] 9. **The gates** (0.8).
  - The scenario gains L512, P256 with its burst, and R256 concentrated and spread, beside R128. P256's edits are asked for from few threads (DESIGN.md, risks), lay walls across the routes held at that moment, and the run counts the fields rebuilt; L512 counts promotions moved and held back.
  - Done when: the criteria hold on one valid run, and D-CBCY4M2MH23FPM7A's budgets name the new figures in `tools/harness/trials.json`.

## Runs on the reference machine
`scenario-world` after steps 2, 5 and 7, and for step 9. After 2 and 5 it shows what the prototypes said, by R128 alone; a step that pays less than half of what its row in DESIGN.md says stops the plan for a look, not a retuning.

## Children
None planned. Steps 1 to 5 touch perception and navigation, 6 and 7 the mobs' ground, 8 the store and the client's replica. Steps 1 and 2 can go side by side, and so can 8 with any other; 3 and 5, and 6 and 7, follow each other.

## Verification
- **Criterion 1, the tick:** step 9's run, L512, R128 concentrated and P256 with its burst at 8 ms raw p99 or less over 1,000 ticks each, the spin beside them, and fields rebuilt during the burst above zero.
- **Criterion 2, the reduced tier:** step 7's module tests, and the counts of the L512 phase.
- **Criterion 3, position, tick and id only:** the tests of steps 4, 6 and 7, `server/src/sim.rs#the_same_inputs_give_the_same_actor_states_whatever_the_generation_threads_do` with a mob in each tier and one that crosses, extended in step 7, and `server/tests/allocation.rs#steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` with a mob in the reduced tier. Its regions wait on the owner's answer (DESIGN.md, Regions): moved out, the criterion's wording changes with their word; kept, they follow step 5 at flow's 1.1 and 1.6.
- **Criterion 4, the downlink:** step 9's run, R256 both ways, the busiest client at 500 kbit/s or less.
- **How it plays:** the owner on the demo servers after steps 3, 4 and 7.
