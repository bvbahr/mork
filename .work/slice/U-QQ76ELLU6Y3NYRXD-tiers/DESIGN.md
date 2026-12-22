# Design

## Problem
A tick with a horde near moving players takes 16 to 18 ms of CPU at p99 on the reference machine, twice the budget, whether 32 or 128 zombies hunt. The horde's count does not lead it: with the same 128 zombies and the players standing it takes 4.8 ms. What leads it is work done again for every player that moved, light first, then where that player can be walked to. So tiers alone, which step fewer mobs, would not make the tick fit. The same work also makes a poor hunt: on fresh ground the first pursuer waits 14 s for its first route, and steers straight at its prey until then.

## Where the tick goes

### How it was measured
Five runs on the reference machine, each a throwaway prototype never merged, named by their stamps: `953e0b80c1` (today's tick, split by stage, one cause varied at a time), `96d7ed2892` (each cut alone), `d556b092a9`, `e1b1d40a6d` and `e95e7e8a2f` (the cuts together). Phases last 1,000 ticks. Every claim was committed with what would disprove it before its run (`git log` of this file holds the originals).

**The clock, which every comparison here depends on.** A sim thread that is mostly idle runs at the processor's idle clock, and speeds up as its work grows: a fixed spin timed each tick took 305 us in light phases and 70 to 140 us in heavy ones, a factor of four. So the raw CPU of two phases does not compare their work. Figures are given raw, which is what the gate judges, and *at the idle clock*, each tick scaled by its own spin, which is what compares work. A tick that fits 8 of 33 ms leaves the thread idle enough to stay near that clock, so a stage's cost there is about what it will cost once the tick fits. The scaling overstates a tick whose clock other threads warmed, and memory-bound work.

### What leads it
Today, 128 zombies at one crowd of eight pacing players (`953e0b80c1`): 17.0 ms raw p99, 29.8 at the idle clock.

| Stage | Mean, ms at the idle clock | In the slowest hundredth |
|---|---|---|
| World light of seen players | 8.2 | 11.4 |
| Finding each goal's cell again | 6.2 | 8.8 |
| Graph and field builds | 3.8 | 6.2 |
| Sensing beside the light | 2.1 | 2.2 |
| Stepping | 0.8 | 0.9 |
| Holding ground, telling clients | 0.8 | 0.8 |

The first three peak in the same ticks: of the ten dearest ticks of the light and of the builds, seven or eight are among the slowest ticks, since one player's move drives all three. With 378 zombies stepped at four sites sensing reaches 3.9 ms and stepping 1.5, so they lead once the first three are cut.

| Candidate cause | What would have disproved it | Outcome |
|---|---|---|
| World light | standing players leave the tick within 1 ms | stands, and leads: standing takes 17.0 ms to 4.8 |
| Goal lookups | no growth with pursuers, or under 1 ms | stands: 115 to 124 lookups a tick, 8.8 ms |
| Graph and field builds | under 1 ms, or time that does not follow units | stands: 6.2 ms |
| Sensing beside the light | under 1 ms at 504 | stands at 504 only |
| Stepping | under 1 ms at 504 | stands at 504 only |
| Telling clients | under 1 ms with 120 mobs and eight clients | disproved as a lead: 0.4 ms |
| Holding ground voids every light and goal | no more floods or lookups in those ticks | small: 0.4 ms of its own; what it voids goes with the cuts below |
| The peaks fall together | one stage alone over budget in the slowest ticks | stands |
| The pacing is no player's play | walking floods less than half as often as jumping | disproved: walking floods 78 % as often, and one moving player alone gives 12.4 ms |
| The clock moves | the spin stays within a tenth | stands: a factor of four |

So the pacing gate is the game's own and not the harness's: any player who walks from a horde pays for it.

### What the approach was shown to do

| Workload | Today, raw p99 | With the approach at 4,000 units, raw p99 | At the idle clock |
|---|---|---|---|
| R128 concentrated, players pacing | 16.2 to 17.1 | 5.8 | 6.0 |
| R128 concentrated, lights carried | 14.8 | 5.8 | 5.9 |
| P256, four sites | 13.4 to 20.8 | 6.9 | 7.6 |
| P256 with the edit burst on the routes | 19.5 | 6.3, at 3,000 units | 12.4, overstated: the burst warms the clock |
| L512 within 48 m | 16.8, 478 of the 504 standing frozen | 5.9, 89 stepped fully | 6.1 |
| 254 mobs at one player, as R256 concentrated | not run | 6.8 | 7.0 |
| 504 mobs all within the full tier | 16.7, 378 stepped | 9.2, at 3,000 units | 10.5 |

| Claim of the approach | What would have disproved it | Outcome |
|---|---|---|
| Looking every fourth tick lights a quarter of the players | over two floods a tick | holds: 1.9 |
| A goal found again only for a change near it | over eight lookups a tick while walls go up | holds: 5.9 |
| The reduced tier needs no table of ground | over 1 ms for 480 mobs' turns | holds: 0.1 ms, 1.8 us a turn |
| A smaller route budget still leads to the prey | routes that end over 2.5 m from the place wanted | holds in every pursuit, 1.3 to 2.0 m in the last run; twice slightly over in an earlier one, 2.6 and 2.7 m |
| The desk's edits fit once a chunk's hash is kept up by the edit | 48 edits over 1 ms, or P256 with its burst over 8 ms at the idle clock | **disproved** in the fourth run, 9.2 ms raw; the edits were not the cause, as the next row shows |
| The burst's slow ticks are the harness's asking threads | the same edits with nobody asking over 8 ms; or the threads asking without an edit within 1 ms of none | holds: 6.8 ms at most with nobody asking; 9.1 against 6.0 with threads that ask for nothing |
| The chunk a mob last read, kept at hand, saves it a fifth | less than a fifth saved | **disproved**: 8 to 12 %. Dropped |
| Mended graphs leave the budget to the routes | graphs over half of the units | **disproved** in the pursuit: 68 %, and 92 % with a wall a tick. Building by the column replaced it |
| Graphs by the column at 3,000 units give as many routes as today | more steps without a route than today | holds on ground hunted before: 55 % of steps without one against 95, and 58 against 77 in R128 |
| The same on fresh ground (counts, taken on the build host) | the first route, or half of the pursuers with one, over a second later | holds as worded: 37 ticks to the first route, not 421. The bound was too soft: for 10 s of a pursuit by 256 only 7 % had a route, against 11 to 28 % today. 3,000 is too few; 4,000 is level with today or above it throughout |

## Approach
In the order the figures pay. Each cut is exact unless it says what it changes in play.

### 1. A goal's cell is found once
A pursuer's goal is a place a player was seen at or heard from, and many pursuers hold the same one. A class keeps the cell found for each such place, and finds it again only when a voxel changed near enough to change the answer. Today every pursuer finds its own, and any chunk that arrives anywhere voids them all.

### 2. Light goes only as far as it can be seen by
Light loses a level at every open voxel, so no light farther than `MAX_LIGHT - seen_from_level` steps from a body, 11 at the shipped content, can raise it to a level any mob sees at. The flood stops there: 0.33 ms, not 1.5. It holds for carried lights as for the world's; beams are walked, not flooded, and do not change. A threshold lowered by content widens the flood and never the error.

### 3. Mobs look at a player every fourth tick, all of them together
Every mob looks at the player in seat `s` on the ticks where `(tick + s) % 4` is 0, so two of eight players are lit a tick, still one light a player whatever the number of mobs.

Fairness is why the stagger is by the player's seat and not by the mob:
- everyone is noticed, and lost from sight, at most 3 ticks (100 ms) later than today, whatever their seat and however many mobs watch;
- what lasts four ticks is always looked at, and crossing a 1 m doorway at 5 m/s takes six. With a stagger by mob one of a pack would notice at once, so standing before more mobs would be worse than the sum of them;
- between looks a mob acts on the place it saw, never on a newer one it did not see;
- hearing stays every tick, in both tiers, since it is a distance and costs next to nothing;
- an attack, when survival-loop adds one, tests where the player is and not where it was seen.

A player very near a mob may see it turn in steps of 100 ms. The owner judges that in play; the interval is a constant, moved into content only if play asks for it.

### 4. Routes come sooner, from a third of the units
- A build stops once the cells its followers stand in are settled, with a margin for where they will be by then, and is not thrown away when the ground changes under it: it goes on, and its field is replaced soon after. This is what pays on fresh ground: 62 ticks to the first route, not 421.
- A graph is built a column at a time, where a field asks. An edit, or a chunk that arrives, marks only the columns it can reach. Today it drops every graph it can reach whole, and in a pursuit graphs ate nearly the whole budget. The field over columns is the field over whole graphs, cell for cell.
- `GRAPH_UNIT` becomes 16, from 64: a graph step costs 120 ns a unit today where a field's costs 480 to 580, so the budget bounds units and not time. `nav_work_per_tick` becomes 4,000, from 12,000: 2 to 3 ms at the idle clock. Both are the owner's to set.

### 5. The full tier is where a mob's step can be read
A mob is stepped fully where every chunk its step can read lies within the two chunks about a player that are held. For zombie_1 that takes in every place within about 14 m of the player across, and a little less above, by its height. It is position only. Today the whole ring of chunks about the mob's own must be held, so a zombie 8 m away can stand frozen (L-EGNTXGUIBVJQPXUD). Content is refused at load if a kind sees farther than the full tier is sure to reach, so nothing outside it could have seen a player.

There is no hysteresis: a mob on the edge changes tier at no cost, and a memory of its tier would be one more state to replay.

### 6. The reduced tier
A live mob outside the full tier takes a turn every 8 ticks, on `(tick + id) % 8`:
- it moves at its own pace toward the place it remembers, until it gives up, or else wanders, a column at a time under its kind's own step and drop limits;
- its ground and headroom are read from the world itself, the seed with every edit over it, at the centre of its body. So it walks under roofs and in caves, and needs no table of column tops;
- it hears every tick, and sees nothing, which section 5 makes safe;
- it is told to clients with the pace it moves at, so their easing carries it between turns.

**A client sees it.** It is some 14 m away or more. What is unverified is its body's width and not its ground, so the worst a player sees is a shoulder up to 0.35 m into a wall. Hiding it until verified would make hordes appear at 14 m.

**Promotion.** When a mob comes into the full tier and its ground is held, its place is checked by the movement code's own collision rules: solid support, and its whole body clear. If its own place fails, the places about it are tried, nearest first in a fixed order; if all fail it stays reduced and tries at its next turn. No mob is stepped fully on ground that is not held and checked. At most 32 are checked a tick, by id. The scenario counts those moved and those held back.

### 7. An edit does not hash its chunk again
A chunk's hash becomes a sum of one term a voxel, so an edit moves it by two terms: 2 us, not 47. The gate's burst, up to 48 edits a tick, spends about 2.3 ms on hashes alone at the idle clock, and the shipped limit of 24 half that, beside a pursuit that leaves little room. Server and client share the function, so both ends change in one build.

### Regions: not in this slice
Nothing in the figures needs them. The reduced tier reads the world and searches nothing, and a sealed-in pursuer's cost is bounded by the budget. What a region prepass would still save is the build that relaxes a whole box before it finds a follower sealed in, which no measured workload has. They would cost 1.1 and 1.6 of flow's step 4a-i, and about 6.1 MB a class at 1,000 places. Proposed to the owner: they move out, with both open findings, to the unit that has a search too long for a field. The criterion stands until the owner says so.

If they stay, the findings resolve so: refuse only a pursuer whose own built cell is in a region the goal's region was not reached from, keep that refusal with the goal it was made for, and label a graph a column at a time as it is built, so that no pass is paid ahead of its tick.

## Memory
All sized at freeze from content. The shipped content has 16 actors, 8 players and one navigating class; L512 needs 536 actors.

| Table | Size | Shipped | L512 |
|---|---|---|---|
| Kept light, by seat and no longer by actor | 568 B a player | 4.5 KB, from 9.1 | 4.5 KB, from 300 |
| Verdicts, actor by seat and no longer actor by actor | 24 B a pair | 3 KB, from 6 | 103 KB, from 6.9 MB |
| Which seats a mob sees | 8 B an actor | 128 B | 4.3 KB |
| The place each player was last looked at | 40 B a player | 320 B | 320 B |
| Goals found | 96 B a player, a class | 768 B | 768 B |
| Stale columns | 32 B a place, a class | 32 KB at 1,000 places | the same |
| A mob's tier, for its counters and its promotion | 1 B an actor | 16 B | 536 B |

The reduced tier's ground and the edit's hash need no table.

## What a player would notice
- Zombies find their way round a wall in a second or two on fresh ground, not after 14.
- Zombies beyond 16 m walk and wander instead of standing still, and none freezes 8 m away.
- Being noticed, and shaking a zombie off, can take a tenth of a second longer.
- A horde of 128 at a crowd, and 504 across the world, no longer overrun the server's share of the machine.

## Alternatives considered
- **Tiers first, as the milestone planned.** With today's light and lookups the tick takes 16.8 ms with only 26 mobs stepped.
- **A stagger by mob.** It spreads the sensing but still lights every player every tick, so it does not cut what leads, and it is the unfair one.
- **Keeping a flood across neighbouring voxels**, as B-YHZKS4NJBEIHOW4T suggests. It keeps 50,653 voxels a player and must be mended at every edge the body crosses; the bounded flood is exact, keeps nothing, and is cheap enough.
- **Seed tops for the reduced tier's ground**, the milestone's plan. They are a table to size and keep, know no interior, and would put a mob on the roof it was walking under. The world itself is read at 1.8 us a turn.
- **Mending whole graphs after an edit.** Exact, but fresh ground still pays for whole chunks, and columns on demand do its work too.
- **A cap on the mobs stepped fully.** It would freeze some of those nearest a player.
- **Fewer edits a tick.** The edits were not the cost.

## Risks and open questions
- **504 mobs all within 14 m of players** take 9.2 ms raw. No criterion asks it: L512 is spread over 48 m. But a hunt gathers its mobs, so an L512 left to run comes near it. The tick still ends well inside its 33 ms.
- **P256 with its burst was measured at 3,000 units**, not at the 4,000 proposed, which cost P256 0.9 ms more without a burst. The gate decides; if it fails, the budget is the first thing to lower.
- **The burst's asking threads take 3 ms from the tick.** The gate asks for its edits from few threads, or it judges the harness.
- **R256's downlink was not measured.** The milestone's arithmetic holds it, and R128 took 303 to 309 of 500 kbit/s; but mobs that stood still beyond 16 m now move.
- **A route's quality** was judged by how far it ends from the place wanted, not by how a hunt looks. The demo servers answer that.
