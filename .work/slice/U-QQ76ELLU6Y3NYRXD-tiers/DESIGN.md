# Design

## Problem
A tick with a horde near moving players takes about 16 ms of CPU at p99 on the reference machine, twice the budget, whether 32 or 128 zombies hunt. The horde's count does not lead it: the same 128 round standing players take 4.8 ms. What leads it is work done again for every player that moved, the light on them first, then where each can be walked to. So tiers alone, which step fewer mobs, would not make the tick fit. The same work makes a poor hunt: four sites of 64 hunters finish nine fields in 1,000 ticks, and 95 % of the steps that ask for a heading get none.

This design settles what makes the tick fit near players (sections 1 to 6) and its gates. The reduced tier cannot be settled without a price nobody has measured, so it is a design step of its own (section 7). Criterion 2 stands and waits for it.

## Where the tick goes

### How it was measured
Six runs on the reference machine, each of a throwaway prototype. STATE.md, Evidence, gives the source of every figure here, and every claim that was committed before its run, with its outcome.

A p99 is the gate's: the 990th of 1,000 ticks in ascending order. It is given *raw*, which is what the gate judges, and *at the idle clock*, which is what compares work: a mostly idle sim thread runs at the processor's idle clock and speeds up by a factor of four as its work grows, so each tick is scaled by a fixed spin timed beside it. The scaling overstates memory-bound work, and ticks whose clock other threads warmed.

### What leads it
128 zombies at one crowd of eight pacing players, `a.128.jump`, 16.7 ms raw p99 and 29.1 at the idle clock:

| Stage, ms at the idle clock | Mean of the phase | Mean of its 11 slowest ticks |
|---|---|---|
| World light of seen players | 8.0 | 10.9 |
| Finding each goal's cell again | 6.1 | 8.7 |
| Graph and field builds | 3.7 | 6.0 |
| Sensing beside the light | 2.1 | 2.2 |
| Stepping | 0.7 | 0.8 |
| Holding ground, telling clients | 0.9 | 1.1 |

In every one of those 11 ticks the first three are each above their own median, since one player's move drives all three. With 309 mobs stepped (`b.504close.jump`) sensing takes 3.8 ms and stepping 1.5, so they lead next. The pacing is not the harness's: players who only walk cause 77 % of the floods, and one moving player alone makes 12.4 ms raw.

### What the prototypes showed

| Workload | Today, raw p99 | Prototype, raw / idle clock | Phase, route budget |
|---|---|---|---|
| R128 concentrated | 16.1 `f.r128.none` | 5.8 / 5.8 | `g.r128.whole.u04`, 4,000 |
| The same, lights carried | 14.8 `a.128.jump.lit`, 128 mobs | 5.8 / 5.8 | `d.r128.lit`, 4,000, 120 mobs |
| P256 | 13.4 `g.p256.none`, 20.3 `b.p256.jump` | 6.9 / 7.4 | `g.p256.whole.u04`, 4,000 |
| P256 with the edit burst | 19.5 `f.p256.burst.none` | 7.4 / 14.8 | `f.p256.burst.all`, 4,000 |
| | | 8.0 / 12.2 | `f.p256.burst.most`, 4,000 |
| | | 6.1 / 12.0 | `g.p256.burst.u03`, 3,000 |
| P256, 24 edits in every tick | 36.6 `b.p256.walled` | **11.3 / 14.6** | `d.p256.walled`, 4,000 |
| P256, one edit in every tick | not run | **9.9 / 11.8** | `f.p256.dug.most`, 4,000 |
| L512 within 48 m | 16.7 `b.504far.jump`, 26 stepped | 5.9 / 5.9, 89 stepped | `f.504far.most`, 4,000 |
| 254 mobs at one player, not R256 | not run | 6.8 / 6.7 | `d.254one`, 4,000 |
| 504 mobs close | 16.3 `b.504close.jump`, 309 stepped | **10.6 / 12.4**, 503 stepped | `f.504close.most`, 4,000 |
| | | **9.1 / 10.2**, 504 stepped | `g.504close.whole.u03`, 3,000 |

The rows in bold are over the budget, and Risks takes them up. The prototypes are not quite the approach: from the fourth run most of their builds went on through a change of ground, their looks went by seat, and their reduced mobs moved by their centres alone. No phase ran the last cuts at 4,000 units for the burst, L512 or 504 close.

## Approach
In the order the figures pay. A cut is exact unless it says what it changes in play.

### 1. A goal's cell is found once
Many pursuers hold the same remembered place, and today each finds its cell for itself, again whenever a chunk arrives anywhere.
- A pursuer keeps its answer, `none` included, until its place changes or a change of ground reaches the answer. One does when the region that already drops graphs, which flow proved to hold every cell a change can alter, meets a chunk the answer can come from: those of the up to four columns nearest the place, in its own layer and the one below.
- Answers found in a tick are shared within it, by body class and exact place, in a table with room for one an actor. So a tick looks up at most the distinct places its pursuers hold, which can be several of one player.

### 2. Light goes only as far as it can be seen by
Light loses a level at every open voxel, so none from farther than `MAX_LIGHT - seen_from_level` steps, 11 at the shipped content, reaches a body at a level mobs see at. The flood stops there. A lit player then costs 0.31 ms, not 1.45.

The exception is the sky's floor, which lifts any sky light at all to `sky_floor`. Where a phase of the day sets it to the threshold or above, the faintest glimmer is seen, so such content keeps today's whole reach. That is decided once, over every phase, because a body's kept light outlives a change of the sky's level. The shipped floors are 1 and 2 under a threshold of 4.

### 3. A field stops at its followers
Nearly nine tenths of what today's builds spend on fields they finish goes to goals their hunters have left by then. So fields are small, and first for those who have waited.

**It is drawn to its followers.** Cells are settled by their *key*: the cost, and the least a walk from there to the columns the followers stood in at the start can cost. That least goes by the class's own costs, whatever content sets: a straight column costs at least the cheaper of a plain and a diagonal step, a diagonal one the cheaper of a diagonal and two plain. No edge costs less than it brings that down, so a cell is still settled at its final cost, and after all a heading from it leads to.

**A build ends once all is settled up to six plain steps past its farthest follower's key**, 3 m for what they walk meanwhile. That one number tells settled cells from tentative ones: `Field::cost` gives none from it on, since a descent probes neighbours of any cost. Where it gives one, the heading and the look ahead through a passage are the whole field's.

**One lookup gives a follower's cell** to look and heading alike. It reads the field's box and no more, and answers a cell, none, or *not built yet* where a held column without its graph comes first. Nobody takes an answer past such a column, or what other fields built would turn a hunter.

**What a lookup needs is ground its build must have.** Where a look or a heading comes to *not built yet*, that column is asked for and built on the budget before a search goes on, for a heading the columns its step leads to as well, and no look ends a build while it waits for one. Nothing else may ever ask: one on a ledge can have its only cell in the chunk below, and a search from there has no use for the ledge's own column. So *not built yet* is always for a while. Headings spend under 1 % of the units on it.

**A build looks for its followers as it goes**, where they stand on that tick, at every plain step past its goal's key. A look costs a unit for each follower not yet found, beside the ground it asks for. None begins with the budget spent, and what one costs over the budget the next ticks pay, or the budget would move where a build stops.
- One found stays marked, for its class and this start of the build, or one who walks off would hold the field back.
- One with no cell and no column left to build is passed over, or a hunter frozen on ground that has gone would hold up every build.
- One follower in six cannot be reached, mostly under a cliff or in a pocket, and nothing tells it from one with a long way round. Once a build has found somebody, it goes on for the others only while no hunter without a route waits for another goal.
- A change of ground in a column it has read restarts it, for its queue names cells that may be gone. So where the ground changes on every tick, nothing is promised.

**A follower reads the build under way** where its cell is settled, for that is final until a restart.

**Next is the goal whose hunters have together waited longest for a route to it**, those with a route to an older place among them, or a pack whose prey drops down a cliff stands above it until it forgets. Slots that ground or a follower marked wait until every hunter has some route.
- A hunter's wait is over on every tick it has a route to its own goal, however it came by it, a slot it shares included. It is counted once the tick's goals and slots are settled, or packs that change between goals would never be seen served, and a lone hunter would wait for good.
- A follower whose new goal has a field leaves the build for it. One whose new goal has none stays, since a route to an older place is better than none, and once it has that route its wait runs from the build's start. A rebuild of the route it already had gives it nothing, and its wait goes on. A build that all have left is dropped on that tick.
- A hunter that leaves a build without a route has had its turn, and its wait starts again: one whose goal becomes none, or who turns to another target whose goal is not the build's. Or a pack that keeps changing target would be served before a lone hunter for good.
- So a lone hunter without a route has its turn: beside packs of `n`, none of whom has waited longer than `k` ticks, its goal is next once it has waited longer than `n` times `k`.

**A pursuer takes its goal's slot whether covered or not**, as today. While a stopped field gives it no heading it marks that slot, and no other, steers straight and is counted. The mark touches no build, so asking every tick restarts nothing.

**What changes in play, as the owner accepted (2026-12-22, zombie-routes):** a hunter with a long way round can go without it while others wait. Its marked slot waits while any hunter has no route at all, and nothing bounds that. On new ground 5 hunters in 100 were left so at least once for over 150 ticks, longer than they remember: 613 of 11,520 at 16 and 4,000, 582 of 11,264 at 16 and 6,000. Spells that long of hunters who have a way, whatever the reason, come to 7 for 100 hunters, where today it is 25. Waiting for everybody loses none, but serves half of the hunters in time.

**What judges it.** Today's hunters mostly have no route, so to be no worse is little. A route is of use while its hunter remembers (`hunt.give_up_s`, 150 ticks). So of a world's hunters who by then have had a heading, or whom a whole field of their goal would give one, nine in ten shall have had one. That says they set out in time, not that they arrive, so how long they then go without is judged beside it. Sections 3 and 5 get there only together.

Turned down: a set distance past the farthest found, and the goal of the one hunter who has waited longest, both under the bar; a turn owed to a slot marked for 150 ticks, whose longest wait stayed; an old route kept until the new field covers, which leads where the prey no longer is. Restarts only where a build has read the changed ground brought no route sooner in the prototype. They were built all the same (U-XPX2QVLH4PW5QHTI), for the restarts they spare on ground that is still loading.

### 4. Mobs look at a player every fourth tick, all of them together
The interval is content, `world.look_every_ticks`, 4 in the base set; this section reads it as 4. It is at least 1, and
no longer than any hunting kind's `hunt.give_up_s`, or a mob woken by a noise could forget the player before it looked.

A player is looked at on the ticks where `(n + id) % 4` is 0. `id` is their actor's: it is what criterion 3 names, and lasts as long as they are in, where a seat passes from one player to the next. `n` is how many ticks the sim has run since the server started, the one under way not counted, with mobs and players or without. It is a new counter in the sim's own state, 64 bits wide so that it never wraps, which would skip a phase at an interval that is no power of two. The tick's number would not do: a period the sim overran is skipped and keeps its number, so on a server that misses every other one, half of the ids would never be looked at. All mobs look at once so that standing before more of them is not worse than the sum of them.

A mob holds a sight of a player while it saw them at their last look: that look's tick and their full handle, so that one who leaves, and one who takes the slot after, never passes it on. A mob that was not stepped at the look, or has come since, holds none until the next.

Each tick a mob settles, in this order:
- **Whom it hunts.** The nearest it holds a sight of, from where the mob stands now to each player's pose at their look, ties to the lower actor id. On a look's tick that is today's rule, and no mob has to keep a pose. With no sight it keeps the target it has; if they have left, it lets them go, and for that tick stands and hears nobody, as today.
- **What it hears.** Its target's noise, unless this very tick's look saw them; with no target, the nearest noise, which wakes it. A held sight does not deafen it, or a landing between two looks would be lost, which today is heard. Others' noise does not reach a mob that has a target, as today.
- **Where it goes.** To the newest place a look or its target's noise gave since it took this target, never to where a player went unseen and unheard. Turning to another drops the place and the count kept for the one before, as today, and turning back starts from their last look. But a noise of its target marks the sight it holds of them: that sight counts only while they stay its target, and once it has turned from them they are as one unseen until their next look, or it would turn back to a place older than the last it knew. The mark says whom it may hunt and changes no verdict: what the look saw, and when, is still what the desk is told. A noise's place outlasts the quiet ticks after it, or the mob would turn from where it just heard them. While it holds a sight it stops at its reach from that place, a noise's too, or it would creep up on a standing player between looks.
- **When it gives up.** The count is 0 on a tick with a sight or a noise of its target, and one more on every other the mob steps, so it starts at the look that fails. A noise under a held sight counts as heard, not as a target found again. A hit of its own that does damage sets the count to 0 as well, and moves no place (slice/bashing, section 5).

A change of ground or light is seen at the player's next look, by the world as it is then, and one whose box is not held at their look is unseen until the next (D-V7BDVW6K5X63QNOG). Collision takes new ground at once.

**What proves it** (D-3YO6ARPK7A6DEFIM). A test in the sim's module proves *the schedule*: over many fours of ticks in a row, each handle is looked at in its own phase, once in each four and never twice. The all-round control of the shared world proves *the total*: it reads the hunt's word on until two samples lie a positive multiple of four `hunt_ticks` apart, and between them lights are exactly players times ticks / 4. That holds for a crowd that stays the same and in sight throughout, with nothing unavailable in the window and the mob in the table, so that every tick run is counted. A total is all it proves: one player left out and another lit twice would pass. The hunt that sees ahead lies between ticks / 4 and that total, which are bounds and prove no one player's look. The allocation scenario still asks that some light was made.

**What time a verdict carries** (D-REOPG6HUGDUPRJMU). `Sim::perception` answers the player's last look with its tick, or `NotEvaluated` where the mob has no verdict of it. The last completed tick stays beside that, since scenarios wait out an edit by it. The night's checks go by the look's tick: they wait past one from before the phase, and count each target's looks apart, as two players' fall on different ticks.

**What it changes in play, as the owner accepted (2026-12-22, zombie-looks).** A mob takes in what it sees up to 3 ticks later than today: a tenth of a second at the server's pace, and longer when the server runs late or the ground about the mob or the player is not held. What follows from that can last longer.
- So much later is one who comes into view noticed, and one who leaves it, or is hidden by a new wall or a light put out, lost from sight. Giving up is counted from then, and comes as much later.
- Between looks it goes to where it last saw or heard its prey. On them, it may stand a moment at the place they have left, before it closes in or gives chase.
- Of two players it chooses by where they stood at their last look, so it can go for the one who was nearer a moment ago. It also turns toward whom it saw or heard first, so a nearer player who leaves its field of view by that turn can go unhunted.
- A glimpse shorter than four ticks may be missed, and whether it is depends on the player's id: of the four phases, one misses a glimpse of three ticks and three miss one of a single tick.

Looking every tick instead would add about 2.5 ms to R128, by adding up its stages, and take it from 5.8 to over the budget.

Ids can share a phase: at worst eight players are lit in one tick, 2.5 ms and not 0.6. The report carries the most lit in a tick.

### 5. Graphs by the column, and the route budget
A graph is built a column at a time, where a field asks. Today a change drops every graph it can reach whole, and graphs eat nine tenths of the budget. A field over columns is the field over whole graphs, cell for cell, on three conditions: the columns a cell can be stepped or dropped to from are built before it is relaxed, seldom in all three layers; a change marks every column it can reach, across chunks too; and a scan the budget cuts short goes on where it stopped. A follower whose way leads through a stale column asks for it, and is counted until it is built.

**The two numbers are the owner's: 16 and 4,000, and 6,000 if step 7 leaves room** (2026-12-22, zombie-routes). A graph's unit costs 106 ns today where a field's costs 456, so the budget bounds units and not time; 16 for `GRAPH_UNIT` mends that. With both sections built, `nav_work_per_tick` trades the hunt for the tick. In bold is what falls short of the bar or is over the estimate below:

| `GRAPH_UNIT`, `nav_work_per_tick` | Served in time on cold ground, less two errors: 26 worlds the order was not chosen by | With the 31 it was | Of these 57, under 90 %, and the worst | Ticks of 1,000 without a heading, cold and routed | Builds, p99 ms, raw / idle clock, the worse of R128 concentrated and hunt128 | In P256 |
|---|---|---|---|---|---|---|
| 64, 12,000, unchanged | 91 % | **88 %** | 20, 34 % | 253, 169 | **4.7 / 4.7** | 3.4 / **5.2** |
| 16, 4,000 | 94 % | 92 % | 9, 34 % | 249, 180 | 2.1 / 2.1 | 1.6 / 2.4 |
| 16, 6,000 | 96 % | 96 % | 2, 85 % | 229, 159 | 2.8 / 2.9 | 2.2 / **3.4** |
| 16, 8,000 | 97 % | 96 % | 2, 73 % | 208, 161 | 3.6 / 3.6 | 2.8 / **4.1** |
| 16, 12,000 | 98 % | 97 % | 1, 77 % | 189, 160 | **5.2 / 5.3** | **3.8 / 5.6** |

On routed ground every pair gives 99 %. The estimate is what run `g`'s other stages leave of 8 ms for builds: 4.5 in R128, and in P256 3.5 raw and 2.9 at the idle clock. It judges no tick, which step 7 does, and counts on section 4: with mobs that look every tick, ticks took 11 to 14 ms at every pair. What the budget does not cut is small: at 128 hunters and at 504 the choice of the next goal takes 0.15 and 0.23 ms at p99, a look 0.07 and 0.10.

**Why 16 and 4,000 first, and 6,000 beside it.** Both reach the bar, and only 4,000 fits every estimate. 6,000 serves more evenly, with 2 worlds of 57 under nine in ten for 9, and is over in P256 at the idle clock alone, which no gate reads. But the burst was at its bound at 4,000. So if its gate leaves some 0.6 ms there, it is run at 6,000 too, and 6,000 is taken if it holds. Also theirs: 16 `nav_fields` for 8 save 12 of those ticks at 4,000 on cold ground and 23 on routed, for 4 MB a class; a longer memory buys little.

### 6. A mob steps where its own step's ground is held
Before this step a mob stepped where all 27 chunks about its own were held, which is sure only within 8 m of a player, so a zombie could stand frozen 8 m away. Its step reads less than that (D-7ZSMOGYIDFXYGOEJ).
- **What a step can read** is a box taken from the shared movement's own bounds: to each side, the body's radius and the farthest it goes across in a tick; up, what the slopes' reach already derives (`core/src/world/slope/reach.rs#consumers`), its height over a ledge along each axis and then a tick's rise, or its jump's probe where that is higher, since a tick walks the two axes one after the other and can climb on both; down, the farthest it can fall or descend in a tick; and for a kind that climbs, its ladder probe. The pack's push only changes the wish. Sight takes ground that is not held as opaque, as today.
- **What a slope adds to it.** Once ramps are open, the slope under the farthest voxel of that box is worked out from blocks further out: the longest run sideways and two above (`reach.rs#READS_ABOVE_GROUND`). Today the longest run is what a kind's reads leave of the fixed ring (D-QZISIUP3SJF32466), and this step takes the ring away from mobs. So the box a mob waits for carries the content's longest run and the two above from the start, which is nothing while no content has a ramp, and the cap goes on being counted against the ring, which players keep. Ramps of 5 cells would take 2.5 m across and 1 m above off the distances below, so opening them checks again that a mob which could see a player is wanted.
- **Wanted** in the full tier is a mob whose box lies in chunks that are each within the sim's reach of a player. That is position alone, and ground left over from earlier visitors does not count. For zombie_1 it takes in every place within 15.5 m of a player across, 12.8 m above and 14.3 m below; it sees 12 m from its eye, so wherever it could see a player it is wanted.
- **Ready** is a wanted mob whose box is held. Only such a mob takes a full step, and not while the reduced tier has it falling (section 7). Ground comes six chunks a tick, nearest first: a lone player who crosses a chunk's edge waits about seven ticks for the far row, and several who move at once wait longer. No bound is promised.
- A mob that waits is told, perceives nothing new, and is the reduced tier's to move (section 7). Those wanted and not ready are counted apart from those not wanted, whether they moved or not.

The full tier moves nothing over ground that is not held.

### 7. The reduced tier
Designed in step 8 from a prototype (proto/tiers-reduced, never merged). Its two reviews and every figure are on the shelf, drive-calls/2026-12-23-reduced-tier/design.md, whose part 0 is the last word there. The owner's questions are on the sheet far-zombies.

**Decided before it:** it reads the ground from the world itself (the owner, 2026-12-22, horde-tick, far-zombies-ground = real-ground). Which tier a mob is wanted in is position alone, as in section 6. It moves only between standing places, its whole body cleared all along; the last place of a way over an edge is the one with nothing under it, and from there it falls. Pace, pauses and giving up count ticks passed and not turns. It joins neither the routes nor the pack.

**What it reads.** The held chunk, else the edited one, else what the generator makes of that voxel; all three say the same. A turn keeps what it has read within a bounded span, and a voxel that another has displaced there is read and counted again. The reader keeps the generator's cells about its last read.

**One round, one allowance.** Falls, turns and promotion checks go through one round over the ids, from the last one served. A tick is allowed 500 reads and a turn or a fall 128, and a mob is served only while 128 are left. Due is a mob that falls, each tick; one whose last turn is 15 ticks ago; one an edit touched; one just demoted or restored; and one whose ground has just come to be held. A mob that is not served stands, or stays in the air where it is with its speed kept.
- The count of reads is the only bound, and it bounds all but one thing: a fall or a check too large for it, below. A turn that reaches it drops the piece it was at and keeps the way before it. A fall that reaches it is not taken, and is tried again as the only one served in a tick with the whole 500; if that does not do, the mob waits for held ground. Once its box is held, the fall is again the only one served in its tick and reads held chunks alone, as many as it needs. A check too large for a turn is tried again the same way. No allowance bounds those reads, and the report gives them apart (`reduced_held_reads`), so its most in a tick is not all that a tick read.
- So a kind too large for a first piece on flat ground stands while it is reduced. By estimate that starts at a body of some 2 m by 3 m (large-kinds on the sheet).

**In the air.** A mob in the air whose box is not ready falls by the shared step, with no input, over the world's own ground, and is the reduced tier's until it lands. Nobody has to be near. Content is refused at load if a kind's fall cannot leave its place: gravity or a terminal speed too small to move an offset at a chunk's far side in a tick.

**A turn clears a way, and the mob walks it.** The turn clears the 15 ticks to come, a tick's piece at a time: across by `Collider::walk` on x and then z, ledges included, then down by `Collider::fall` by a step height at most, and at least the three skins `rests_on` uses. A piece is taken whole or not at all, and one that climbs along x leaves z to the next. The places are kept, one is taken a tick, and nothing is read between turns. A piece that ends in another chunk passes both checks again in that chunk's frame: nothing solid in the body, and something under it unless it is past an edge. Moving on turns alone would hop on a client (`capi/src/remotes.rs#teleported`).

**Edits.** Each changed voxel of a tick is noted in `Sim::set_voxel`. A mob is touched if a note lies in the box about the place it stands at, its support and all its kept places, grown by the body, a step height and one voxel. The filter before it takes every chunk column between the box's corners. A touched mob loses its way and is due; its turn first checks the place it stands at, and it falls if nothing bears it.

**One owner a tick.** Full on the ground goes to reduced as soon as its box is no longer wanted and held, with no way. Full in the air goes to falling, with its velocity. Falling goes to reduced only by landing, also when its box is ready again. Reduced goes to full on its turn, if its box is wanted and held and its body overlaps nothing and rests on something; what is left of its way is dropped. One that fails takes the turn and is asked again at the next.

**A mob with a target** goes straight at the place it last knew and stands where that is stopped. Its unseen ticks count and its target is looked up each tick, so it never walks on after a player who has left. While its ground is not yet held it perceives nothing, as today (D-7ZSMOGYIDFXYGOEJ). No edge stops a mob, hunting or wandering, and one with a block in its body is stuck until dug out (the owner, 2026-12-23, far-zombies). So a way that comes to a drop deeper than a step height leads the mob off the edge, and it falls by the rule above; the way ends there and a new one is cleared where it lands. What it was at, a wander's leg or a pursuit, may go on.

**The price.** On the reference machine L512 takes 334 µs p99 of the 1 ms (20261223T210557Z-scenario-world), and 361 µs since the horde walks straight (20261225T163004Z-scenario-world). Before that, on gpc21, 504 mobs with falls, turns, checks and edits at once took 6.9 of the reference machine's 7 spins to 1 ms at p99 in the worst ground, on the fourth run, and not every failure was in it. All chasing at once, a mob waited up to 71 ticks. Only `scenario-world`'s L512 on the reference machine judges it. If its stage is over 1 ms there, the 500 reads are lowered first; if no count holds both 1 ms and a walk, it goes to the owner.

**Accepted:** a faller that waits may be seen to hang, or to fall on for up to one floor interval on a client told of its fall (D-HKFKA4OYWIGSJOTG). Nobody is near it. How often that is within a client's interest is not measured: L512's report counts the falls and the waits of all mobs, wherever they are.

**Turned down:** a step each tick with no way ahead. It would need no kept places, and paid 8.0 to 13.3 spins for wandering alone.

### 8. Over the edge
**Dropped:** the owner ruled on 2026-12-23 that the horde's zombie finds no routes at all (D-4CAVBY52XNUR55NB), so drops are not built into them. What follows is what was proposed before that.

The owner's word (2026-12-22, cliffs-and-words, cliff-behaviour = over-the-edge): a hunting zombie goes over the edge after its player, and takes a way round where that is short. The numbers below are proposals until the owner answers the over-the-edge sheet.

**Today** a mob without a heading, or standing in its route's goal, steers straight and off cliffs. Four things can keep one on top: a long way round; a route to an older place; a place last seen on the top; something in the straight line. Which one leads is not known, so it is counted first.

**A drop is an edge of the graph**, one way, up to 15.5 m where today it is 1.5. Past `drop_limit_m` each voxel layer costs 10 more, so the field weighs edge against way round for every hunter by one number, and never leads into a pit with no way on to the goal. A way round is taken if it is longer by less than about the cliff's height, 9.6 m at 11 m, which a hunter covers within the 5 s it remembers. A flat price a drop would make a stepped slope look like a wall.
- 15.5 m is one more chunk layer to read, and matches the field's box. A cell's layer offset goes to −2, predecessors are read two layers up, and an edit reaches up by the leap. A leap only adds cost, so section 3's keys and stop hold. A passage counts walking edges only.
- A player last seen in the air past the lip gives the ground under that place as the goal, which is a fact of the world: `find_cell` looks down as far as a leap. A hunter in the air uses the same lookup.
- One that saw its player last on the top and heard nothing stands there and forgets. Walking on would be new knowledge (D-TDBHLMSH64FG3TOK); if the count finds this over a fifth of the time spent above, it goes to the owner.
- A hunter over about 12.8 m above its player may not be stepped (section 6), and stands on top until section 7 is built.

**What passes:** on the hunts, from seed 401 on, no figure worse and at most 30 cold ticks not hunted; of 48 hunters at laid cliffs of 3, 7 and 11 m, 45 are below and hunting within 10 s of the landing; at 11 m nine in ten go round a way 5 m longer, and nine in ten go over where it is 25; ticks stepped, grounded and over 1.5 m above the player at most half of today's; and step 7's gates as written. P256's burst is the main risk, since it is at its bound and an edit would reach further up.

Turned down: leap links beside the graph, which read the same and need a table of their own; and a steering rule, blind to roofs, parapets and pits. Left out: fall damage, a pause at the edge, jumping gaps.

### Regions: priced before they are built
**The owner's criterion stands.** The proposal to move them out is withdrawn: it said that no workload has the builds they save, and the hunts have them. On the 26 worlds, 16 to 27 % of the units go to builds that end having found none of the followers they still have, since a whole box is searched for hunters nothing can reach.

A trial with regions that cost nothing took 44 of the 275 ticks without a heading off on cold ground, and 23 to 31 of 190 on routed. That is no bound: their answer came at once, where real ones need the graphs of the whole box first, which on cold ground is what such a build pays for. They would cost 1.1 and 1.6 of flow's step 4a-i, and about 6.1 MB a class at 1,000 places. Labels made a column at a time would answer neither connection across columns nor negative reachability. So the plan prices real ones within the budget once section 5 is built. 16 and 4,000 reaches the bar without them and fits what is estimated to be left for builds, which is what the owner can weigh putting them off by.

## Memory
All sized at freeze from content. The shipped content has 16 actors, 8 players, 8 fields and one navigating class; L512 needs 528 actors (504, 8, and the scenario's 16 held back).

| Table | Size | Shipped | L512 |
|---|---|---|---|
| Goals found in a tick | 48 B an actor | 768 B | 25 KB |
| Each player's last look: handle, tick, pose | 40 B a player | 320 B | 320 B |
| Where each field, and the build in hand, stopped, with its followers' bounds | 20 B each, a class | 180 B | 180 B |
| Where each hunter stands, and whose ground its lookup asks for | 26 B an actor | 416 B | 13 KB |
| Whom the build in hand has found, the farthest of them, and what a look owes | 1 B an actor, 8 B a class | 24 B | 536 B |
| How long each hunter has had no route to its goal, and when the build in hand began | 4 B an actor, 8 B a class | 72 B | 2.1 KB |
| What a drawn build's queue is longer by | 4 B for each unit the least of a diagonal column costs, a class | 56 B at zombie_1's 14 | the same |
| Stale columns | 32 B a place, a class | 32 KB at 1,000 places | the same |
| Where a column's scan was cut short | 4 B a class | 4 B | 4 B |
| Verdicts by pair, and kept light by actor, as today | 24 B a pair, 568 B an actor | 6 KB, 9 KB | 6.7 MB, 300 KB |

The last row is not kept by seat, since a seat's next holder would inherit it. A held sight is the pair's verdict, for as long as its tick and handle are those of the player's last look, and takes one bit more beside it, the mark of a noise since. The count of ticks run is 4 B of the sim's.

## What a player would notice
- A zombie within about 13 m no longer stands frozen, as one could at 8 m, once the ground there has loaded. Farther ones still stand, until the reduced tier.
- Being noticed, and getting out of a zombie's sight, behind a new wall or by putting out a light too, can take a tenth of a second longer, and more when the server runs late; it gives up that much later as well. A glimpse shorter than that may go unseen.
- Between looks a zombie goes to where it last saw its prey, so it may stand a moment at the place they have just left. Of two players it may take the one it noticed first, or who was nearer a moment ago. What it hears of its prey it follows at once, as today.
- Hunters have a route most of the time: four packs of 64 on new ground go without one, out of reach of their prey, for about 250 ticks in 1,000, where today it is 700. Of those who have a way, some nineteen in twenty set out on it within the 5 s they remember their prey; today none does. One who strays past what its pack's field covers, or comes to it from farther off, goes straight at its player until the next field takes it in.
- A horde of 128 at a crowd no longer overruns the server's share of the machine.

## Alternatives considered
- **Tiers first, as the milestone planned.** With today's light and lookups the tick takes 16.7 ms with 26 mobs stepped.
- **A stagger by mob.** It still lights every player every tick, so it does not cut what leads.
- **Keeping a flood across neighbouring voxels.** It keeps 50,653 voxels a player and must be mended at every edge the body crosses.
- **Mending whole graphs after an edit.** Graphs still took 68 % of the units in a pursuit, and 92 % with an edit a tick.
- **A chunk's hash kept up by the edit.** Out of the plan: it saved 43 us an edit, and the burst's raw p99 was no lower with it. It comes back only if the burst's gate fails at the real cadence.
- **Seed tops for the reduced tier's ground**, the milestone's plan. They know no interior, and would put a mob on the roof it was walking under.
- **A cap on the mobs stepped fully.** It would freeze some of those nearest a player.

## Risks and open questions
- **Section 3's bar is a mean, and new ground has bad worlds.** At 16 and 4,000 the 31 worlds alone leave it open, at 89 % less two errors. The worst of them serves a third of its hunters there, all at 6,000 and three quarters at 8,000 and 12,000, so a single world tells little of a pair. Lasting pursuits, spells without a heading longer than a hunter remembers, fall from 123 ticks a hunter to 78 on the 26, but grow in the two worst, from 254 and 228 to 312 and 301.
- **Ground that keeps changing** was tried at one voxel a second at each of four sites. Hunters are served as without it, and wait 10 ticks on average for a newer field on routed ground and 14 on cold, one in a hundred 2.5 and 5 s. Digging without a pause restarts the builds that have read the dug column each time, and is not covered.
- **504 mobs all close to players do not fit**: 9.1 ms raw at 3,000 units, 10.6 at 4,000. L512's row spreads its mobs over 48 m, but a hunt gathers them, and four close groups satisfy the row's written bounds too. It is a recorded overload and not headroom; L512's mobs start spread (the owner, 2026-12-22, horde-tick, how-the-500-stand = spread-start): at each site the 126 start at the centres of a fixed 14-by-9 grid over the 96 by 96 m about its centre, its two players pace there as P256's do, the mobs hunt as they will, and the gate reads the 1,000 ticks after a warm-up of 300.
- **A pursuit edited in every tick does not fit** either: 9.9 ms raw with one edit a tick, 11.3 with 24. The criterion's burst ends after some 80 ticks. Step 7 runs it beside the gate, reported and not judged.
- **The burst is at the bound at 4,000 units**: 7.4 raw in one variant, and 7.995 in a later one, inside by less than the width of the gate's bucket. It was never run there with graphs by the column.
- **R256's downlink** holds with mobs beyond 16 m moving: 425 kbit/s of 500 gathered, 382 spread (step 9).
