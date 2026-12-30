---
phase: finalize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - A bench on the reference machine times a tick of far turns, walking and falling, over a cold town on the new ground
  - The budget's weights come from measured costs, and the dearest lawful tick stays within the far zombies' share, 1 ms at the 99th percentile
  - A turn that finds no room in a tick is made later, the same in every run whatever the workers' speed
---

# task/far-turns

## Purpose
On the new ground a far zombie's turn is charged by numbers that say nothing of what it costs, so a tick over a town may take several times its share. This makes the far zombies keep their 1 ms there, before the new ground comes to main.

## Scope
In: the falls and turns of the reduced tier on a world with `worldgen.faceted` (`fall_mob_faceted`, `turn_mob_faceted`, `walk::clear_faceted`), what they may do in a tick, and a bench of it.
Out: the old ground, where nothing may change; zombies in full care; how the squares of the map are made (task/square-table).

## Context & constraints
- Three faults, read in the code at 3e226a011: a chunk is charged 16 and a column of plants 4, whatever they cost; the charge is made after the work and never exceeds 128 (`SERVE_READS`); and the steps of a way, up to fifteen of the full step, are not charged at all.
- One turn alone may ask for eight chunks. With a house in each that is over the whole share, so a turn may have to go on over several ticks, as a horde's held try does.
- The hordes' costs, measured on the reference machine, are in `server/src/sim/herds/cost.rs` (task/hordes-on-facets). The hordes' pass and these turns share one cache of chunks and plants, where a horde's held try is kept.
- It lands with the new ground: its diff goes into task/building-plans' branch, never to main by itself.
- Taken from the backlog item B-2CS5FBT3EPCWPOAA.

## Next
-

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The reference machine, dd43efacd, 2026-12-27, two runs of `far_turns::bench`, others at 0.0 % of its CPU, 504 zombies, 2000 ticks a case, share 1 ms, p50 and the two runs' p99: as_served (walkers and hordes over a town, a travelling player) 1.83, 2.76 and 2.90; walking over a cold town 2.57, 2.82 and 2.95; falling there 2.50, 2.78 and 2.66; 373 warm turns in one tick 16.15, 16.68 and 16.66; the dearest tick found 17.06, 17.36 and 17.30. A step of a way costs 2.5 µs at p99 and is not charged. All lines: far-turns-rob1.txt among the shelf's briefs.
- - 2026-12-27, reference machine, two valid runs of 29e5acba5 (far-turns-prices-rob1.txt on the shelf): a step takes 2.4 to 3.1 us at the median, 33 to 46 % of it gathering its cells; the hardest walk made, 386 sweeps, 0.10 ms; the pass over edits and the walk of all mobs at most 0.2 ms of the 1; 504 hunters in the wood today 1.0 ms at the median and 1.7 at p99, every turn late.
- 2026-12-27, reference machine, two valid runs of e58b28077 (far-turns-cache-rob1.txt on the shelf), the larger cache: no case slower at the median and warm turns 11 to 14 % faster; the town as served 0.75 ms at the median and 1.44 at p99 (1.86 and 2.80 before); 504 hunters in the wood build 2,086 chunks in a minute (38,288 before) and are late 0.1 % of the time (100 % before), with ticks of up to 6 ms until the round's stop is built. One gathering for a way saves 14 to 25 % and changes none of 504 ways.
- 2026-12-27, reference machine, two valid runs of 2b346acda (far-turns-capped-rob1.txt on the shelf), the round under its cap of 850 units: 0.51 to 0.72 ms at the median in every case; p99 0.58 to 0.66 on natural land, in a wood and over cold ground, but 1.0 to 1.1 in a warm town, 1.25 with walkers there and 1.53 with hunters. Walkers in a town get 71 % of their way without a cap, hunters in a wood 44 %.
- 2026-12-27, reference machine, two valid runs of the trial (far-turns-once-rob1.txt and far-turns-once.diff on the shelf; d2fa5b3d5 with the trial's edits), the round under the same cap of 850 units: at most 0.82 ms at p99 in every capped case, and no round over 0.87 in both runs. Walkers in a town get 14,678 of the 14,957 m they get without a cap (98 %, 71 before), hunters there all of theirs.
- c4c6c65dd, 2026-12-27: 2390 tests of core and server; its bench does the very same turns, steps, sweeps and metres as the trial in all 34 cases.
- 1ecf9ce22, 2026-12-27, the code's review and its fix round: a fall pays for its look, a removed plant is never read from the cache, a way that cold ground ends goes on when its places are taken; the check of the fixes found nothing open but the workers' speed (far-turns-code-review-astra.md and far-turns-code-fixes-review-astra.md on the shelf). 2393 tests of core and server.
- 1ecf9ce22, 2026-12-27, reference machine, two valid runs (far-turns-fixes-rob1.txt on the shelf), the first two criteria: every capped case at most 0.81 ms at p99, but one of 0.96 in one run, from a single burst of 24 ticks that the other run lacks at the same work; taking the faster run of each tick, no case over 0.80. 504 zombies falling at once over warm ground: 225 a tick, 0.24 to 0.29 ms at p99.
- 49a4ae460: 2417 tests of core and server and the analysis on the merge with the roof's step 1b.
- The third criterion, with task/squares-in-sim in the same tree: the sim reads squares from the table alone, and a prompt and a slow worker give the same turns (`a_far_mob_s_turns_are_the_same_however_fast_its_squares_are_made`, server/src/sim/worker_speeds.rs).
- On main since d8aeb9d69 (2026-12-30), with the new ground. Its code is that of 507250ae8, where CI, the suite on deb19 and the whole load scenario pass (slice/faceted-ground, Evidence).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog (recorded with the other small leftovers of zombies on the new ground): a fall is charged some three times what it takes on warm ground (504 falls 0.60 ms at p99, charged 1900 of 850 units), so a crowd that falls far from everyone comes down at under half speed
- [x] backlog (recorded with the other small leftovers of zombies on the new ground): a zombie put down by a join or a spawn (`actors.rs`, `StoreFacetGround`) still asks the store for ladders, as does a chunk with more than eight runs of them; the test that shared and single steps agree has no climbing
