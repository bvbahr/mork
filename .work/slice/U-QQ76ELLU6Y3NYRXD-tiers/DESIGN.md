# Design

## Problem
TODO, from the attribution below.

## Where the tick goes
Written before any measurement of this slice (2026-12-22), so that a figure can contradict it. The slowest ticks are the slowest hundredth of a phase, which is what a p99 judges; a stage's cost is its CPU in those ticks, not its mean over the phase.

Bounds, from the budget and not from a run:
- a stage breaks the tick alone when it takes more than 8 ms in the slowest ticks;
- a stage is worth a step of its own when it takes more than 1 ms there, an eighth of the budget, at the count L512 has of what it scales with: 126 mobs and 2 players a site, 504 mobs and 8 players in all;
- a stage leads when it is the largest there.

| Candidate | Why it is suspected | What would disprove it |
|---|---|---|
| World light of seen players | a flood covers 50,653 voxels and runs at most once a tick for each seen player whose body box or whose residency revision changed | with the same horde and the players standing, the tick stays within 1 ms of what it was; or the stage is under 1 ms in the slowest ticks |
| Goal lookups: each pursuer finds its goal's cell again whenever the place it remembers moves | up to 12 column scans of 16 layers each, outside the navigation work budget, repeated by every pursuer of the same player | the stage does not grow with the pursuers at the same pacing, or is under 1 ms with 126 pursuers |
| Field and graph builds | 12,000 units a tick, spent whole while any goal moves | navigation less its goal lookups is under 1 ms in the slowest ticks; the stage's time does not follow its units |
| Sensing beside the light: the table scan, the verdicts, sight lines | every mob reads every actor slot, so it grows with the square of the table | 504 times its cost for each mob is under 1 ms |
| Moving: ground held, heading, push, jump test, step | linear in the mobs stepped, each reading many voxels through a hash lookup | 504 times its cost for each mob is under 1 ms |
| Telling clients | eight clients each rank every actor | under 1 ms with 120 mobs and eight clients |
| Holding ground: a chunk that arrives anywhere changes the revision every light is reused by, and the epoch every goal is found by | pacing players cross chunk edges | ticks in which the revision changed flood no more often and look up no more goals than the others |
| The stages' peaks fall in the same ticks | a player's move drives the light, the lookups and the builds at once | the slowest ticks are over budget by one stage alone, the others at or under their own medians |
| The pacing is the harness's cost and no player's play | every player walks and jumps at once, every tick | a straight walk at 5.0 m/s without a jump already changes a body's box in two ticks of three (a 0.5 m voxel is 3 ticks of walking and the box has two edges on each axis), so the floods without the jump stay above half of those with it |
| The processor's clock: a sim thread that is mostly idle runs slower under the powersave governor | the same work would then read as more CPU in a light phase than in a heavy one | a fixed spin timed each tick takes the same within a tenth in every phase |

Written after the first two runs and before the third, which has every cut of the approach prototyped together:

| Claim of the approach | What would disprove it |
|---|---|
| The cuts together make the tick fit at the clock an idle server runs at | a workload of the criteria (R128 concentrated, P256, L512 within 48 m) over 8 ms at p99 with every tick scaled to that clock |
| Looking for each player every fourth tick lights a quarter of them a tick | more than two floods a tick with eight players |
| Finding a goal again only for a change near its place bounds the lookups while walls go up | more than eight lookups a tick, one a player, over a phase of edits every tick |
| The reduced tier is cheap with no table of ground | more than 1 ms for the turns of 480 mobs, an eighth of the budget |
| A smaller budget for routes still leads a hunter to its prey | the routes lead on average more than 2.5 m from the place wanted, half a second of a player's walk, which is how old a pose the wire already lets a client be told |

Written after the third run, which disproved the first claim above in the walled pursuit (edits, and graphs dropped whole by them), and before the fourth:

| Claim of the approach | What would disprove it |
|---|---|
| A chunk's hash kept up by the edit, not made again from its 4,096 voxels, lets the desk's edits fit beside a pursuit | edits at the roof phase's cadence, 48 a tick, still take more than 1 ms in the slowest ticks; or P256 with its burst is over 8 ms at p99 at the idle clock |
| Graphs mended by the columns a change can reach, not dropped by the chunk, leave the route budget to the routes | graphs still take more than half of the units while walls go up or players cross chunk edges; or no field is finished in a second of either |
| A field that stops once its followers' cells are reached makes 4,000 units a tick enough | in R128 concentrated a larger share of the pursuers' steps go without a route than today at 12,000 units |

Written after the fourth run, in which the first claim above failed again (the burst's ticks, and none of them for the edits' own cost), and before the fifth:

| Claim | What would disprove it |
|---|---|
| The burst's slow ticks are the harness's: 64 threads ask the desk for the edits and take the processor from the sim | the same edits at the same cadence, taken from a list inside the sim with no thread asking, leave the burst's ticks over 8 ms at p99; or as many threads that ask without editing leave the tick within 1 ms of the pursuit without them |
| The chunk a mob last read kept at hand makes its step and its sight lines cheaper | sensing, steering, jumping and stepping together cost a mob less than a fifth less at the idle clock |
| Graphs built by the column, where a field asks for one, a build that looks for each follower once, and 3,000 units a tick, are enough | a larger share of the pursuers' steps go without a route than today at 12,000 units, in the pursuit as in R128 concentrated; or graphs still take more than half of the units in the pursuit |

Written after the fifth run, which could not judge its last claim on fresh ground: the phase without cuts ran first and left the sites' graphs built. Units and routes are counts of ticks, not times, so any machine can judge this one, with a fresh server for every variant:

| Claim | What would disprove it |
|---|---|
| On ground where nobody has hunted yet, 3,000 units a tick with graphs by the column give a pursuit its routes no later than today's 12,000 | the first route, or half of the pursuers with one, comes more than a second later than today |

## Approach
TODO

## Alternatives considered
TODO: and why they lost. These are harvest candidates for decision records.

## Risks & open questions
- TODO
