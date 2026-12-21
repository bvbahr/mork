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

## Approach
TODO

## Alternatives considered
TODO: and why they lost. These are harvest candidates for decision records.

## Risks & open questions
- TODO
