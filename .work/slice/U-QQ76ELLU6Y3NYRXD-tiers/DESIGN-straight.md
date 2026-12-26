# The horde's zombie walks straight

A step of slice/tiers. Read against task/tiers-walk e1195fcf and task/tiers-gates 945c2969. Nothing was built or run for it. "Estimate" marks a figure nobody has measured. Sizes are in the slice's own unit (PLAN.md).

The owner's word (D-4CAVBY52XNUR55NB): zombie_1 finds no routes. It walks straight at what has its attention, slides off what blocks it and will bash. Route finding stays in the code for other enemies, and costs nothing while none uses it.

## What is true already
- A kind finds routes when its content has a `navigation` entry. Without one it walks straight; `Sim::step_mob` also falls back to that whenever it has no route. The walk, giving up and the last place seen or heard need no new code.
- With no routing kind, `Routes` is not made at all.
- **The catch:** the pack's spreading lives inside `Routes` and in the same content entry. Taking `navigation` away from zombie_1 would also let a horde collapse into one spot.

## Design

### 1. The choice, in content
- **`navigation`** on the actor kind, as now. Absent means straight. It needs `hunt`, and a set with a routing kind must state `capacity.nav_fields`, `capacity.nav_field_box` and `world.nav_work_per_tick`, or it is refused at load.
- **`spacing`**, new, needs `hunt`: `separation_m`, `separation_weight` and `separation_candidates` move here. `squeeze_cells` stays in `navigation`.
- **`hunt`** gains `stuck_m` and `stuck_s`, required (section 5). zombie_1 starts at 0.15 m and 0.5 s. Refused at load: `stuck_s` under a tick or not under `give_up_s`; `stuck_m` not above zero, or not under what the kind walks in `stuck_s`.
- zombie_1's `hunt.give_up_s` goes from 5 to 60 in step 3, before P256 runs, for the owner to tune ("i think we might tune the 5 seconds memory to a higher value, like 60 seconds"). The runs report how many hunters stand at an empty place, which grows with it.
- zombie_1 loses `navigation` and gets `spacing` with today's numbers. The base set drops its three navigation sizes, so a mod that adds a routing enemy is told at load what to state.

With no routing kind loaded the server makes no graphs, fields, queues or follower tables, spends no navigation budget, and an edit marks nothing for rebuilding. Only the spacing table is left: 18,224 B for 264 actors, each hunter's last commanded move included.

### 2. What a hunter does each tick near a player

| It has | It walks to | It stops |
|---|---|---|
| a player in sight | the place its last look or noise gave | about its reach of that place, 1.5 m: it slows over a short stretch round the reach, 0.15 m for the zombie, and stands at the near end of it (`brake_distance` in `server/src/sim/states.rs`) |
| a player it lost | the place it last saw or heard them | within its kind's `hunt.arrive_m` across (0.25 m for the zombie, as wherever 0.25 m is written here), and forgets when its memory runs out |
| a noise that woke it | where the noise was made | the same |

It slows because one that went from full pace to rest at its reach was pushed out and walked in again on every few ticks, and the crowd round a player trembled. Then spacing pushes it, the jump rule is asked, and the shared `movement::step` moves it. The jump rule does not change (D-ZJUQEWFEX5COOMCE); zombie_1 jumps some 0.65 m, so it never gets up two whole blocks.

**What the ground does to it.** Each row is a course. The hunter starts at (0, 0) on level ground and heads for a goal it goes on knowing; the wall's near face is at x = 3 m, and it is one block thick and four high unless said. Its body is 0.7 m wide, so it stands at x = 2.65 when it touches the wall. Places are across, in metres.

| Course | Goal | Clearance | Where it ends |
|---|---|---|---|
| Closed wall, at a slant | (6, 4) | none | Slides, slower as it nears; stands at the wall within 0.15 of z = 4 |
| Closed wall, head on | (6, 0) | none | (2.65, 0), facing the goal: it stands and presses (the owner) |
| Wall that ends at z = 2.5 | (6, 4) | open beyond | Slides off the corner and arrives |
| The same wall | (6, 0) | open beyond | (2.65, 0): it does not look for the end |
| Inner corner, second wall at z = 2 | (6, 4) | none | (2.65, 1.65) |
| Door, middle at z = 2 | (6, 2.5) | 1 m, so 0.3 for its centre | Slides into it, passes, arrives |
| The same door from (2.5, 0), goal far to the side | (4.5, 6) | the same | Touches the far jamb, which stops only its sideways walk; passes, arrives |
| Door, middle at z = −2 | (6, 2) | the same | At the wall within 0.15 of z = 2: the door was not on its way |
| Slit, 0.5 m, at z = 2 | (6, 2.5) | under its body | At the wall, as if closed |
| Ladder standing free in its way | (6, 0) | open | Walks through, arrives |
| Ladder on the closed wall | (6, 0) | none | (2.65, 0), never higher |
| Off an edge above a ladder's top | below the edge | open | May land on the ladder's top; walks off it and arrives |
| Ledge of one block | (6, 0) | 2.3 m above the ground | Up on it, arrives. With less room: as a wall |
| Corner of a one-block ledge, diagonally | (6, 6) | the same | Up on it, arrives |
| Ledge of two blocks | (6, 0) | open | (2.65, 0) |
| Edge with a 3 m drop | below, at (6, 0) | open | Falls, walks on, arrives |
| Pit 2 m wide and 1 m deep | (8, 0) | open | In the pit, against its far side |

### 3. The same mind far away
The reduced tier walks straight, forgets by the same count and goes over edges. A far hunter that stopped as soon as either axis was blocked would end elsewhere than a near one, which slides. So a hunter's piece keeps the axis that is free, and its way ends only when neither moves it (on main since f4c09a35). A wanderer's leg ends at a wall.

**Both tiers run section 2's courses and end within 0.15 m of each other,** each heading for the same remembered place of a player it no longer sees, with memory enough to get there. Arriving at a player in sight is a course of its own, held to each tier's own stopping distance. These differences on the way are allowed, and no others:
- a far hunter is not pushed by its pack, so it never steps to a door (section 4), and takes up its pace at once;
- it walks to within 0.25 m of its place even where a near one stops at its reach;
- after a climb along x it leaves z to the next tick;
- it follows ground that drops by up to its step height, where a near one falls;
- it answers an edit or a new turn only when it is served.

**On a change of tier** the target, its place and its count of unseen ticks stay as they are. Section 5's sample starts anew, in both directions.

### 4. Spreading
The spacing table moves out of `Routes` to the sim and exists when any kind has `spacing`. How the push joins a hunter's wish has changed since: outside a door's lane it is damped along the lines to its neighbours, from what the hunter was last told to do, so that a dense crowd settles (`joined` in `server/src/spacing.rs`).

The owner's spacing criterion stays, and a straight pack is held to it as a routing one is: outside the door's zone no pair is nearer than 0.5 m on more than a tenth of its ticks, nor after both have left the zone, and a push is left out only within the zone. For a horde that follows a walking player the tenth is a quarter (the owner, 2026-12-25, crowd-apart = good-enough).

**The doubt is the door itself.** D-RKBGQLEFAYO4LGIZ found that the push can cancel the walk in a one-lane passage, and relaxes it for a hunter whose route goes there. A straight hunter has no route to say so. A course decided it: two ranks of four, at a 1 m door on the line of their goal. One alone passes well within the arrival bound of `sim/pack.rs`; of the eight none had passed after 400 ticks. So the door rule is in: a hunter that is stopped and pushed looks along the wall in front of it, and if a one-lane opening its body fits is within 1 m, it moves by its wish alone. That is inside the agreed zone, which reaches 2 m. Along an unbroken wall the push always stays.

**That alone is slow:** all eight pass, but the last arrive after 9.8 s, because a hunter that wishes straight at its goal has less and less sideways wish as it nears the door's line. So such a hunter **steps to the door** instead of moving by its wish (the owner, 2026-12-24, sheet drive-calls/2026-12-24-door, pack-at-a-door = step-to-it):
- It must be stopped by the wall, have an opening one lane wide within 1 m along the wall it stands at, and have its goal past that wall. Whether the pack pushes it does not matter (the owner, 2026-12-25, sheet drive-calls/2026-12-25-door-play, last-one-at-the-wall = step-too): the last of a pack has nobody behind it, and stayed at the wall right beside the door for as long as its player stood still.
- It goes sideways along the wall at its full pace, to the nearest such opening, and goes on facing its goal. Once its body fits the opening it goes through.
- **It holds on to the opening it chose** until its body is through the wall. Nobody pushes it until its body is in the wall; from there the pack's push is back, so that two who enter on one tick come out apart. It slows a hunter there and never stops it (the owner, 2026-12-25, sheet drive-calls/2026-12-25-lane-push, lane-push = take-it, knowing that a few attacks get one zombie fewer through). It lets go at once when the opening or the way to it is closed, when something behind the opening stops it, when its goal is no longer past the wall, or when its time for the step is up. A rule that asked anew on every tick turned a hunter back in the middle of a door to another door at a right angle beside it.
- **It steps to no door twice.** For each of the four directions it remembers the farthest wall it has stepped at and the door it took there. A new step that way needs a wall beyond that one, or in the same wall a door nearer the goal. Where two walls with a door each meet, each wall's door lies back through the other's, and without this a hunter goes round the corner for ever: 124 did in 480 runs of 20 s.
- So the steps come to an end, whoever pushes: only so many walls and doors lie between a hunter and a goal that stands still, and each step has its time. One that may not step goes on by its wish and the pack's push, which slides it along a wall until it stands. That a pack then settles is measured, not proved. Standing is what lets it bash, so a rule that errs has to err towards it.
- It forgets the walls when it takes a new target or none, when it changes tier, and when its goal has moved 2 m from where it was at the first step it remembers; a step it is in the middle of goes on. So a player who shuffles behind a wall cannot send it round, and one who goes elsewhere is followed. A player who runs 2 m and back all the time behind such a corner can, for as long as they run.
- What this gives up: a door closed and opened again in front of a hunter in the middle of its step, with its player still in the same place, does not draw that hunter a second time. It stands, and bashes.
- It is the one exception to walking straight. It looks no farther than the wall it stands at, and seeks no way.

**The last of eight reaches the player within 8 s** (the owner, the same sheet, time-at-a-door = round-number). The number is a round one above what was measured, 5.1 to 7.6 s from five starting places. It catches a later change that slows a pack; whether it is fast enough is judged in play. It takes the place of 5.6 s, which was reckoned for a pack with routes.

### 5. Where each hunter stands
One definition, used for counting here and to start bashing in slice/bashing, whose section 3 is why states 2 and 4 are as they are.

**The sample.** Each hunter keeps a place and a tick. Whenever it is `stuck_m` or more from that place, across, the sample becomes here and now. It is *stuck* once the sample is `stuck_s` old. The sample is kept only while the hunter is trying to get on (states 5 to 7, and 2 for one farther than 0.25 m from its place across, which its pack holds there): it starts anew after a tick in any other state, with a new target, and on a change of tier. Otherwise one that has stood at a player would count as stuck from the tick its player left, and would bash at once. It starts anew as well when a step to a door begins, so that a hunter that has long stood at a wall is not taken for stuck while it walks to a door just opened beside it. It steps to no door twice, so this cannot keep one from being stuck for good.

**An obstruction** is read in the tick it is used, never kept. Ground that is not loaded reads as solid, so it can be one too: whoever hits an obstruction asks first that there is a block (D-7ZSMOGYIDFXYGOEJ). It is:
- for a hunter not at a player (state 3), the solid blocks its body overlaps, laid into it: they hold it whatever lies ahead, also with nothing ahead of it at all. Such a hunter is *buried*, and evidence that a wall stops the hunters' way leaves it out; or
- the solid blocks its body would enter within one block along an axis its step was stopped on in this tick: one where the speed the step tried, before any block was met, goes along its wish, and it ended with none (the speeds before and after a step do not tell a stop from a body that turns about or slows to nothing); or
- for a hunter within reach of a player in sight, the first solid block on the line from the middle of its body to the same height over **the remembered place**.

**The states,** asked after its step. The first that fits is the one:

| | State | When |
|---|---|---|
| 1 | in the air | not on the ground |
| 2 | under or over its place | within 0.25 m of it across, and more than its step height above or below it. Not one with an open way down to it, which has not arrived. Nor one that would be at a player by 3 with no block in its body. A *stuck* one is in this state too when it is only within its reach of the place across, has no obstruction, and something lies between |
| 3 | at a player | within reach of the remembered place of a player in sight, with no block on the line to it and none ahead. One in its body changes nothing here, since it has what it came for, unless it stands under or over the player (2 and 5) |
| 4 | at an empty place | within 0.25 m of where it last saw or heard one it no longer sees, and with no open way down to it |
| 5 | blocked | stuck, with an obstruction; over an open way down with a block in its body, at once |
| 6 | stuck unobstructed | stuck, with none. Its pack's push can do it, and so can a speed against its wish that dies out: the count says that no block holds it, not what does |
| 7 | on its way | the rest |

Far hunters and mobs without a target are counted apart. It costs 16 B a mob and, for hunters at reach or stuck, a few block reads a tick (estimate: under 0.05 ms for 256).

## What becomes of the tests and scenarios

| Today | Becomes |
|---|---|
| Module courses with `mork.test` kinds in `server/src/sim/` and `server/src/nav/` | Stay, and keep the route code tested. The straight pack gets a kind of its own, `spaced_steerer`, which does not hear; `steerer` stays without spacing, as `sim/pack.rs`'s control |
| `nav/tests.rs`, `nav/tests/doorway.rs`, which take zombie_1's route numbers | Take them from `mork.test:navigator` |
| Content tests that pin zombie_1's `navigation` | Pin its absence and its `spacing` |
| The hunter's lookup, `navigating_kind()` | **Two lookups side by side.** `navigating_kind()` stays for what needs routes, the allocation test's route exercises among them. A new `straight_kind()` finds the one kind that hunts, hears, sees less than all round and has no `navigation`: zombie_1 in the base set, `steerer` in the test set. The scenarios change over in step 3, with the content |
| The 48 worlds' hunts (`hunt_floor.rs`, run by hand) | Two: the routing hunt on a new content set `routing` (the base set, with today's `navigation` for zombie_1 and the three sizes), and a straight hunt that reports section 5's states. The second says how often our worlds stop a zombie for good (STATE.md, Evidence) |
| `hunt`, hunt32, hunt128, R128, R256 | Same placement and gates, with `straight_kind()`. Route figures go, states come |
| P256 | Below |

**The route code stays measured:** a group `routes`, run alone on the `routing` set, runs hunt32 with `navigating_kind()` and today's route figures. Reported, not judged, and only when a change touches `server/src/nav`.

**P256.** Placement, burst volume and cadence stay. The checks on route rebuilds and crossed routes go. Three windows are compared: the 150 ticks before the burst, the ticks with edits (some 93), and the rest of the 1,000.
- In every tick the states, the far hunters and those without a target add up to 256.
- In each window at least 200 hunt on average (the owner agreed). If a trial run gives fewer, the workload is mended or the owner asked, before the judged run.
- After the burst, once the desk is idle, every blocked hunter's obstruction is read once each `stuck_s`, the least time in which a hunter comes to be blocked: at the 100 ticks first written here the count hung on which hunters stood blocked at some nine moments. How many different hunters are blocked on their way into a voxel **the burst itself laid** is reported, and the buried, with one laid into their body, apart from them. No number is asked: "drop this requirement; there is no minimum or maximum" (the owner, 2026-12-25, sheet drive-calls/2026-12-25-walls).
- Some hunters are at a player (state 3). Those at an empty place are reported apart.

## What the owner will see
- Zombies no longer walk round a building to its door. They come at the wall nearest you and spread out along it.
- They come off roofs and cliffs after you.
- **Until bashing is in, any closed wall, a two-block ledge or a pit stops them for good.**

**How to judge it,** on the demo servers:
1. `demo-doorway`: stand inside in line with the door, then to one side of it. The zombie comes in the first time. The second time it goes straight at the wall between you: where it meets the wall within a metre of the door it steps to the door and comes in, and farther off it stands.
2. `demo-pack`: eight at the door. Do they come through, and do they look like a crowd or a clump?
3. `demo-horde`: walk away over rough ground and off a cliff. Then lay a wall one block high, and another two high.
4. Hide and keep still. They come to where you were and give up when their memory runs out, tried at 60 s.

## Criteria
1. zombie_1 has no `navigation`. A server on the base set has no navigation tables, and its navigation figures are zero after a hunt with edits.
2. Every course of section 2 ends as its row says, in both tiers, with no differences but section 3's.
3. From each of the five starting places of the owner's sheet, eight straight hunters pass a door on their way, the last within 8 s (section 4), and meet the spacing criterion outside the zone and after the door.
4. P256 with its burst holds the tick's CPU at 8 ms p99 on the reference machine and passes its checks; hunt32, hunt128 and R128 hold 8 ms.
5. Every routing course passes unchanged.
6. The owner has played the four demos.

## Steps
Each one merges and leaves the game playable.

1. **States** (0.4). Section 5, its two content values, `straight_kind()` beside the old lookup, which nothing uses yet. No behaviour changes. Needs task/tiers-gates merged.
2. **Spacing on its own** (0.4). Content entry, table, validation, sizing, and the separation counters with the assertions on them. zombie_1 still routes.
3. **Routes off for zombie_1** (0.9; 1.2 if the door rule is needed). Content, the `routing` set, the scenarios' lookup, the courses, P256's checks. **P256 runs on this candidate on the reference machine before it merges;** if it misses 8 ms, the step stops there and goes to the lead with the stages. The owner plays it. `mise run suite-named`.
4. **Far hunters slide** (0.4). After 8c and 8d, whose code it changes.
5. **The other runs** (0.3). hunt32, hunt128 and R128 on the reference machine, P256 again with step 4 in, and the straight hunt on 48 worlds. L512 and R256 stay in the slice's step 9.

2.4 in all, 2.7 with the door rule (estimates; the first version said 1.9). With this, 4b (over the edge) and 5b (regions) close as dropped, and step 7's gate is replaced.

## Tests, and the fault each catches
All are module tests; none starts a server.

| Test | Fault |
|---|---|
| A sim on the base set, after a hunt with edits, has no `Routes`, and the sizing gives navigation 0 bytes | Route work paid for by nobody |
| `spacing` without `hunt`; a routing kind without the sizes; each bound of `stuck_m` and `stuck_s`: refused by name | Content that is silently ignored |
| Routing packs stand in the same places, tick for tick, before and after step 2 | The move changed the push |
| Section 2's courses in both tiers, a routing hunter as control at the door that is not on the way | A slide that sticks, climbs or skips; tiers that disagree |
| A straight pack at the door, with `sim/pack.rs`'s checks; the same pack along an unbroken wall | A pack held in the frame, or one that collapses at a wall or after the door |
| A far wanderer at a slanted wall ends its leg | The slide leaked into wandering |
| Over the reach and back while sliding: target, place and unseen count carry on, the sample starts anew | A change of tier shows as a change of mind, or as being stuck |
| One hunter in each state, and each boundary between two that could both fit: in the air at a wall, moving within reach behind glass, at reach with the glass just removed, a player gone from behind the glass | Double counts, stale blocks, a hunter that knows more than it saw |

## Risks
- **Whether the tick fits is unknown until step 3's run.** P256's burst takes 9.2 to 9.9 ms today. Route work goes, but packs pressed on one wall read more neighbours, and percentiles of parts do not subtract.
- **Hunters end up elsewhere.** They gather at walls and below cliffs, so hunt figures from before and after do not compare.
- **Old saves are refused,** in steps 1 to 3: they change the content types a save is checked against. The demo servers need fresh data folders each time.
- **Far hunters read more at walls.** The 500 reads a tick still bound the cost; the wait for a turn may grow, and L512 shows it.
- **Between this and bashing the horde is weak against any house.** The owner chose that order.

## Decisions this amends
- **D-RKBGQLEFAYO4LGIZ:** spacing gets its own entry. Its rule by routes stays for routing kinds; a straight hunter gets one of its own inside the same zone, and steps to the door.
- **D-4CAVBY52XNUR55NB:** stepping to a door is its one exception, which the owner allowed.
- **D-SAINYWY2CZTTDPCV:** `spacing` joins the entries by which a kind selects its mechanisms.

No cornerstone is touched.

## The owner's answers, 2026-12-23 (sheet drive-calls/2026-12-23-walk-and-bash)
1. A flat wall with the player right opposite: it stands and presses against it.
2. The slice's goals follow: in goal 1 the part on P256 becomes "P256's pursuit holds it with its edit burst laying walls in the hunters' way; at least 200 of the 256 hunt on average before, during and after the burst, the run says where every one of them stands, and some are stopped by the walls just laid". That last part was struck out by the owner on 2026-12-25. In goal 3 regions are struck out.

**The lead's to choose:** the entry names, and that the base set drops its navigation sizes.
