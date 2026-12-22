# Design

## Problem
A tick with a horde near moving players takes about 16 ms of CPU at p99 on the reference machine, twice the budget, whether 32 or 128 zombies hunt. The horde's count does not lead it: the same 128 round standing players take 4.8 ms. What leads it is work done again for every player that moved, the light on them first, then where each can be walked to. So tiers alone, which step fewer mobs, would not make the tick fit. The same work makes a poor hunt: four sites of 64 hunters finish nine fields in 1,000 ticks, and 95 % of the steps that ask for a heading get none.

This design settles what makes the tick fit near players (sections 1 to 6) and its gates. The reduced tier cannot be settled without a price nobody has measured, so it is a design step of its own (section 7). Criterion 2 stands and waits for it.

## Where the tick goes

### How it was measured
Five runs on the reference machine, each of a throwaway prototype. STATE.md, Evidence, gives the source of every figure here, and every claim that was committed before its run, with its outcome.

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

In every one of those 11 ticks the first three are each above their own median, since one player's move drives all three. With 309 mobs stepped (`b.504close.jump`) sensing takes 3.8 ms and stepping 1.5, so they lead once the first three are cut. The pacing is the game's own and not the harness's: players who only walk cause 77 % of the floods, and one moving player alone makes 12.4 ms raw.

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

The rows in bold are over the budget; none is a criterion, and Risks takes them up. The prototypes are not the approach to the letter. From the fourth run their builds went on through a change of ground, where the approach restarts them; the third run's and `f.p256.burst.all` restarted. Their looks went by seat, and their reduced mobs moved by their centres alone. No phase ran the last cuts at 4,000 units for the burst, L512 or 504 close.

## Approach
In the order the figures pay. A cut is exact unless it says what it changes in play.

### 1. A goal's cell is found once
Many pursuers hold the same remembered place, and today each finds its cell for itself, again whenever a chunk arrives anywhere.
- A pursuer keeps its answer, `none` included, until its place changes or a change of ground reaches the answer. One does when the region that already drops graphs (`edit_region` for an edit; for a chunk that arrives or leaves, it and its neighbours) meets a chunk the answer can come from: those of the up to four columns nearest the place, in its own layer and the one below. That region is the one flow proved to hold every cell a change can alter, and an answer is read from nothing but such cells.
- Answers found in a tick are shared within it, by body class and exact place, in a table with room for one an actor. So nothing is evicted, and a tick looks up at most the distinct places its pursuers hold. That is not one a player: a pack can remember several places of the same one.

### 2. Light goes only as far as it can be seen by
Light loses a level at every open voxel, so none from farther than `MAX_LIGHT - seen_from_level` steps, 11 at the shipped content, reaches a body at a level mobs see at. The flood stops there. A lit player then costs 0.31 ms, not 1.45. Carried lights are the same; beams are walked and do not change.

The exception is the sky's floor, which lifts any sky light at all to `sky_floor`. Where a phase of the day sets it to the threshold or above, the faintest glimmer is seen, so such content keeps today's whole reach. That is decided once, over every phase, because a body's kept light outlives a change of the sky's level. The shipped floors are 1 and 2 under a threshold of 4. If kinds ever differ in threshold, the lowest decides. Whether light is `Unavailable` is judged over today's box either way.

### 3. A field stops at its followers
Nearly nine tenths of what today's builds spend on fields they finish goes to goals their hunters have left by then. So fields are small, and first for those without a route.

**A build ends six plain steps (3 m) past its farthest follower**, for what they walk meanwhile. One number, where it stopped in the order it settles cells, tells settled ones from tentative ones. `Field::cost` gives none from there on, that number included, since a descent probes neighbours of any cost. Where it gives one, the heading and the look ahead through a passage are the whole field's.

**It is drawn to its followers.** The order is a cell's cost plus the least a walk on open ground costs from there to the columns they stood in at the start. An edge costs no less than it brings that down, so a cell is still settled at its final cost, and after all a heading from it leads to. The field keeps those columns' bounds beside the number.

**One lookup gives a follower's cell** to heading and build: none outside the field's box or where the column is not held, whatever other fields built there. One held without a finished graph is not built yet, and the build takes no answer past it.

**A build finds its followers as it goes**, at each plain step, where they stand on that tick. A look costs the budget one unit for each follower not yet found, and is finished once begun, or the budget would move where a build stops.
- One found stays marked, or one who walks off would hold the field back. Joining, leaving and a restart clear the mark. A change of ground restarts a build: its queue names cells that may be gone.
- One with no cell and no column left to build is passed over, or a hunter frozen on ground that has gone would hold up every build.
- One follower in six cannot be reached, mostly under a cliff or in a pocket, and nothing tells it from one with a long way round. Once a build has found somebody, it goes on for the others only while no hunter without a route waits for another goal.

**A follower reads the build under way** where its cell is settled, for that is final until a restart.

**Next is the goal whose hunters have gone longest without a route**, their ticks added up: a pack comes first, and a lone hunter's turn comes too. Slots that ground or a follower marked wait behind them.

**A pursuer takes its goal's slot whether covered or not**, as today. While a stopped field gives it no heading it marks that slot, and no other, steers straight and is counted. The mark touches no build, so asking every tick restarts nothing.

**What changes in play:** a hunter with a long way round can go without it while others wait: 2 to 3 % of followers, and 3 to 5 hunters in 100 for longer than they remember. Waiting for everybody loses none, but serves half of the hunters in time, not nine in ten.

**What judges it.** Today's hunters mostly have no route, so to be no worse is little. A route is of use while its hunter remembers (`hunt.give_up_s`, 150 ticks). Of those who by then have had a heading or have a way, nine in ten shall have had one, on cold ground and on routed. Sections 3 and 5 get there only together, and on cold ground not in every world (section 5's table, Risks).

Turned down: a set distance past the farthest found, and the goal of the one hunter who has waited longest, both under the bar; the next build begun within the tick, six times the builds and no route sooner; restarts only where a build read the changed ground, no route sooner; an old route kept until the new field covers, which leads where the prey no longer is.

### 4. Mobs look at a player every fourth tick, all of them together
A player is looked at on the ticks where `(n + id) % 4` is 0. `id` is their actor's: it is what criterion 3 names, and lasts as long as they are in, where a seat passes from one player to the next. `n` is how many ticks the sim has run since the server started, the one under way not counted, with mobs and players or without. It is a new counter in the sim's own state, 32 bits wide, and may wrap, as 4 divides 2^32. The tick's number would not do: a period the sim overran is skipped and keeps its number, so on a server that misses every other one, half of the ids would never be looked at. All mobs look at once so that standing before more of them is not worse than the sum of them.

A mob holds a sight of a player while it saw them at their last look: that look's tick and their full handle, so that one who leaves, and one who takes the slot after, never passes it on. A mob that was not stepped at the look, or has come since, holds none until the next.

Each tick a mob settles, in this order:
- **Whom it hunts.** The nearest it holds a sight of, from where the mob stands now to each player's pose at their look, ties to the lower actor id. On a look's tick that is today's rule, and no mob has to keep a pose. With no sight it keeps the target it has; if they have left, it lets them go, and for that tick stands and hears nobody, as today.
- **What it hears.** Its target's noise, unless this very tick's look saw them; with no target, the nearest noise, which wakes it. A held sight does not deafen it, or a landing between two looks would be lost, which today is heard. Others' noise does not reach a mob that has a target, as today.
- **Where it goes.** To the newest place a look or its target's noise gave since it took this target, never to where a player went unseen and unheard. Turning to another drops the place and the count kept for the one before, as today, and turning back starts from their last look. But a noise of its target marks the sight it holds of them: that sight counts only while they stay its target, and once it has turned from them they are as one unseen until their next look, or it would turn back to a place older than the last it knew. The mark says whom it may hunt and changes no verdict: what the look saw, and when, is still what the desk is told. A noise's place outlasts the quiet ticks after it, or the mob would turn from where it just heard them. While it holds a sight it stops at its reach from that place, a noise's too, or it would creep up on a standing player between looks.
- **When it gives up.** The count is 0 on a tick with a sight or a noise of its target, and one more on every other the mob steps, so it starts at the look that fails. A noise under a held sight counts as heard, not as a target found again.

A change of ground or light is seen at the player's next look, by the world as it is then, and one whose box is not held at their look is unseen until the next (D-V7BDVW6K5X63QNOG). Collision takes new ground at once.

**What proves it** (D-3YO6ARPK7A6DEFIM). A test in the sim's module proves *the schedule*: over many fours of ticks in a row, each handle is looked at in its own phase, once in each four and never twice. The all-round control of the shared world proves *the total*: it reads the hunt's word on until two samples lie a positive multiple of four `hunt_ticks` apart, and between them lights are exactly players times ticks / 4. That holds for a crowd that stays the same and in sight throughout, with nothing unavailable in the window and the mob in the table, so that every tick run is counted. A total is all it proves: one player left out and another lit twice would pass. The hunt that sees ahead lies between ticks / 4 and that total, which are bounds and prove no one player's look. The allocation scenario still asks that some light was made.

**What time a verdict carries** (D-REOPG6HUGDUPRJMU). `Sim::perception` answers the player's last look with its tick, or `NotEvaluated` where the mob has no verdict of it. The last completed tick stays beside that, since scenarios wait out an edit by it. The night's checks go by the look's tick: they wait past one from before the phase, and count each target's looks apart, as two players' fall on different ticks.

**What it changes in play, for the owner to accept.** A mob takes in what it sees up to 3 ticks later than today: a tenth of a second at the server's pace, and longer when the server runs late or the ground about the mob or the player is not held. What follows from that can last longer.
- So much later is one who comes into view noticed, and one who leaves it, or is hidden by a new wall or a light put out, lost from sight. Giving up is counted from then, and comes as much later.
- Between looks it goes to where it last saw or heard its prey. On them, it may stand a moment at the place they have left, before it closes in or gives chase.
- Of two players it chooses by where they stood at their last look, so it can go for the one who was nearer a moment ago. It also turns toward whom it saw or heard first, so a nearer player who leaves its field of view by that turn can go unhunted.
- A glimpse shorter than four ticks may be missed, and whether it is depends on the player's id: of the four phases, one misses a glimpse of three ticks and three miss one of a single tick.

Looking every tick instead would add about 2.5 ms to R128, by adding up its stages, and take it from 5.8 to over the budget.

Ids can share a phase: at worst eight players are lit in one tick, 2.5 ms and not 0.6. The report carries the most lit in a tick.

### 5. Graphs by the column, and the route budget
A graph is built a column at a time, where a field asks. Today a change drops every graph it can reach whole, and graphs eat nine tenths of the budget. A field over columns is the field over whole graphs, cell for cell, on three conditions: the columns a cell can be stepped or dropped to from are built before it is relaxed, seldom in all three layers; a change marks every column it can reach, across chunks too; and a scan the budget cuts short goes on where it stopped. A follower whose way leads through a stale column has no heading there until a build asks for it, and is counted.

**The two numbers are the owner's** (B-IZCKTFB64LTVZQRD). A graph's unit costs 106 ns today where a field's costs 456, so the budget bounds units and not time; 16 for `GRAPH_UNIT` mends that. With both sections built, `nav_work_per_tick` trades the hunt for the tick. On cold ground, what falls short of the bar in bold:

| `GRAPH_UNIT`, `nav_work_per_tick` | Served in time, less two errors, on the 16 worlds section 3 was chosen by | On 31 others | Ticks of 1,000 without a heading, on each |
|---|---|---|---|
| 64, 12,000, unchanged | 93 % | **83 %** | 277, 297 |
| 16, 12,000 | 95 % | 96 % | 209, 224 |
| 16, 4,000 | 94 % | **87 %** | 272, 279 |
| 16, 3,000 | **88 %** | **81 %** | 300, 298 |

On routed ground the first three gave 98 % on the 31. 16 and 4,000 took 2.6 to 2.9 ms at p99 at the idle clock, and what 16 and 12,000 take is not measured; the burst's gate has to hold at whatever pair they take. Also theirs: 16 `nav_fields` for 8 save 25 of those ticks at 4,000, for 4 MB a class; a longer memory buys little, 4 to 6 hunters in 100 more with a heading by tick 300.

### 6. A mob steps where its own step's ground is held
Today a mob steps where all 27 chunks about its own are held, which is sure only within 8 m of a player, so a zombie can stand frozen 8 m away (L-EGNTXGUIBVJQPXUD). Its step reads less than that.
- **What a step can read** is a box taken from the shared movement's own bounds: to each side, the body's radius and the farthest it goes across in a tick; up, what the slopes' reach already derives (`core/src/world/slope/reach.rs#consumers`), its height over a ledge along each axis and then a tick's rise, or its jump's probe where that is higher, since a tick walks the two axes one after the other and can climb on both; down, the farthest it can fall or descend in a tick; and for a kind that climbs, its ladder probe. The pack's push only changes the wish. Sight takes ground that is not held as opaque, as today.
- **What a slope adds to it.** Once ramps are open, the slope under the farthest voxel of that box is worked out from blocks further out: the longest run sideways and two above (`reach.rs#READS_ABOVE_GROUND`). Today the longest run is what a kind's reads leave of the fixed ring (D-QZISIUP3SJF32466, D-4CXQJOFPTWSCCYRH), and this step takes the ring away from mobs. So the box a mob waits for carries the content's longest run and the two above from the start, which is nothing while no content has a ramp, and the cap goes on being counted against the ring, which players keep. Ramps of 5 cells would take 2.5 m across and 1 m above off the distances below, so opening them checks again that a mob which could see a player is wanted.
- **Wanted** in the full tier is a mob whose box lies in chunks that are each within the sim's reach of a player. That is position alone, and ground left over from earlier visitors does not count. For zombie_1 it takes in every place within 15.5 m of a player across, 12.8 m above and 14.3 m below; it sees 12 m from its eye, so wherever it could see a player it is wanted.
- **Ready** is a wanted mob whose box is held. Only such a mob is stepped. Ground comes six chunks a tick, nearest first: a lone player who crosses a chunk's edge waits about seven ticks for the far row, and several who move at once wait longer. No bound is promised.
- A mob that waits stands, is told, and perceives nothing, as a stalled one does today. Those wanted and not ready are counted apart from those not wanted.

Nothing moves on ground that is not held, so nothing needs checking when a mob is wanted again. Mobs outside the full tier stand still until section 7 is built.

### 7. The reduced tier: a design step of its own
Decided, and carried into that step:
- Which tier a mob is wanted in is position alone, as in section 6; ready to be promoted is a wanted mob whose ground is held and whose place has passed the checks criterion 2 names. Until then it goes on taking reduced turns, so a player who sees it sees it move.
- Only a mob that stands on its ground is demoted.
- It moves only between standing places, its whole body cleared all along the way by the shared collision predicates. That one rule answers slits, cut corners, drops, and walls between two places. The prototype moved a centre alone, which can pass all four.
- Promotion goes on from the last id served, so none waits longer than a round, and one that fails tries again at its next turn.
- Pace, pauses, timeouts and giving up count the ticks passed and not the turns. A reduced mob joins neither the routes nor the pack.

Open, and the reason for the split:
- What a cleared turn and a promotion check cost on generated ground read cold, among edits, in buildings and caves, with places that fail, and in the busiest phase of the ids; then the interval and the reads allowed a turn that hold L512's turns to 1 ms a tick, an eighth of the budget. The prototype's 1.8 us a turn, at 53 turns a tick, is a centre's and does not carry over.
- How a mob in the air comes down when the last player near it leaves. Its ground may never be held again, so waiting for that would hang it there for good; its fall has to end within a bound, with nobody coming back.
- What a reduced mob does when its support is taken, or a player builds where it stands.
- What it perceives while a player is in its sight and its ground is not yet held, and what may act on it then.

### Regions: not in this slice
The reduced tier searches nothing, and a sealed-in pursuer's cost is bounded by the budget. But **the hunts speak for them**. 28 to 42 % of the units go to builds that end having found none of their followers, mostly since a whole box is searched for hunters nothing can reach. Regions that cost nothing would take 24 to 45 ticks without a heading off the 200 to 300 there are, and would bring 16 and 4,000 over section 3's bar on cold ground (92 %), today's numbers not (85 %).

That is the most they could bring. Real ones need the graphs of the whole box first, which on cold ground is what such a build pays for, and what is left after that is not known. They would cost 1.1 and 1.6 of flow's step 4a-i, and about 6.1 MB a class at 1,000 places. The proposal to the owner, that they move out, with both open findings unresolved, to the unit that has a search too long for a field, rested on no workload having such builds, and has to be put to them again. Labels made a column at a time would answer neither connection across columns nor negative reachability. The criterion stands until the owner says so.

## Memory
All sized at freeze from content. The shipped content has 16 actors, 8 players, 8 fields and one navigating class; L512 needs 528 actors (504, 8, and the scenario's 16 held back).

| Table | Size | Shipped | L512 |
|---|---|---|---|
| Goals found in a tick | 48 B an actor | 768 B | 25 KB |
| Each player's last look: handle, tick, pose | 40 B a player | 320 B | 320 B |
| Where each field, and the build in hand, stopped, with its followers' bounds | 20 B each, a class | 180 B | 180 B |
| Whom the build in hand has found, and the farthest of them | 1 B an actor, 4 B a class | 20 B | 532 B |
| How long each hunter has had no route | 4 B an actor | 64 B | 2.1 KB |
| What a drawn build's queue is longer by | 4 B for each unit a diagonal step costs, a class | 56 B at zombie_1's 14 | the same |
| Stale columns | 32 B a place, a class | 32 KB at 1,000 places | the same |
| Where a column's scan was cut short | 4 B a class | 4 B | 4 B |
| Verdicts by pair, and kept light by actor, as today | 24 B a pair, 568 B an actor | 6 KB, 9 KB | 6.7 MB, 300 KB |

The last row could shrink if it were kept by seat. It is not, because a seat's next holder would inherit it. A held sight is the pair's verdict, for as long as its tick and handle are those of the player's last look, and takes one bit more beside it, the mark of a noise since. The count of ticks run is 4 B of the sim's. The reduced tier's tables are for its own design.

## What a player would notice
- A zombie within about 13 m no longer stands frozen where today one can at 8 m, once the ground there has loaded. Farther ones still stand, until the reduced tier.
- Being noticed, and getting out of a zombie's sight, behind a new wall or by putting out a light too, can take a tenth of a second longer, and more when the server runs late; it gives up that much later as well. A glimpse shorter than that may go unseen.
- Between looks a zombie goes to where it last saw its prey, so it may stand a moment at the place they have just left. Of two players it may take the one it noticed first, or who was nearer a moment ago. What it hears of its prey it follows at once, as today.
- Hunters have a route most of the time: with four packs of 64 on new ground they are without one, and out of reach of their prey, for about 290 ticks in 1,000, where today it is 700. Of those there who have a way, about nine in ten find it within the 5 s they remember their prey, and in the worst world fewer than half; today none does. A hunter with a long way round can be left without while others wait, 3 to 5 in 100 for longer than those 5 s. One who strays past what its pack's field covers, or comes to it from farther off, goes straight at its player until the next field takes it in.
- A horde of 128 at a crowd no longer overruns the server's share of the machine.

## Alternatives considered
- **Tiers first, as the milestone planned.** With today's light and lookups the tick takes 16.7 ms with 26 mobs stepped.
- **A stagger by mob.** It still lights every player every tick, so it does not cut what leads.
- **Keeping a flood across neighbouring voxels**, as B-YHZKS4NJBEIHOW4T suggests. It keeps 50,653 voxels a player and must be mended at every edge the body crosses; the short flood keeps nothing.
- **Mending whole graphs after an edit.** Graphs still took 68 % of the units in a pursuit, and 92 % with an edit a tick.
- **A chunk's hash kept up by the edit.** Out of the plan: it saved 43 us an edit, and the burst's raw p99 was no lower with it. It comes back only if the burst's gate fails at the real cadence.
- **The chunk a mob last read, kept at hand.** It saved 12 % of a mob's step and senses, under the fifth it was to be worth.
- **Seed tops for the reduced tier's ground**, the milestone's plan. They know no interior, and would put a mob on the roof it was walking under.
- **A cap on the mobs stepped fully.** It would freeze some of those nearest a player.

## Risks and open questions
- **Section 3's bar does not hold on cold ground in general.** It was chosen on sixteen worlds, and on 31 others it falls short at today's numbers (87 % served, 83 less two errors) and at 16 and 4,000 (91 and 87), with 49 and 35 % in the worst world. What would mend it is open: 16 and 12,000, whose time is not measured; regions; or a bar the owner sets lower for new ground.
- **Ground that keeps changing** leaves half to three fifths of the hunters' steps to fields older than the change, with one voxel a second at each of four sites. A hunter waits 17 ticks on average for a newer field on routed ground and 31 on cold, far less than today, but one wait in a hundred lasts 5 and 10 s; and on cold ground fewer are served in time than without the changes (89 %, not 91).
- **504 mobs all close to players do not fit**: 9.1 ms raw at 3,000 units, 10.6 at 4,000. L512's row spreads its mobs over 48 m, but a hunt gathers them, and four close groups satisfy the row's written bounds too. It is a recorded overload and not headroom; where L512's mobs stand, and for how long, is proposed to the owner (STATE.md, Next).
- **A pursuit edited in every tick does not fit** either: 9.9 ms raw with one edit a tick, 11.3 with 24. The criterion's burst ends after some 80 ticks. Which stage leads there is not known, because the harness's threads preempted the sim and the stage timers count that. Step 7 runs it beside the gate, reported and not judged.
- **The burst is at the bound at 4,000 units**: 7.4 raw in one variant, and 7.995 in a later one, inside by less than the width of the gate's bucket. It was never run there with graphs by the column.
- **Threads that ask the desk take 3 ms from the tick** without a single edit (9.0 against 6.0 raw). That does not make the edits free: with nobody asking, most of the ticks that had edits were still over 8 ms at the idle clock.
- **R256's downlink is not measured**, and mobs beyond 16 m will move once the reduced tier is built.
- **A route's quality** was judged by how far it ends from the place wanted: on average 1.3 to 2.0 m in the last run, but 2.6 and 2.7 in two phases of the third, over the 2.5 m it was held to. How a hunt looks is for the demo servers.
