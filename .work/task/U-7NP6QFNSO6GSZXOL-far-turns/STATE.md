---
phase: execute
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
The bench is built (task/far-turns, dd43efacd) and the reference machine says no: the work asked for is itself over the share, so counting it rightly is not enough. In order:
1. The design (being written): far-turns-design.md among the shelf's briefs, from far-turns-design-brief.md there. It must cut the work, pay for it before it is done, and let a turn go on over ticks.
2. Its review, one round of fixes and one verification; then it is built and timed again.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The reference machine, dd43efacd, 2026-12-27, two runs of `far_turns::bench`, others at 0.0 % of its CPU, 504 zombies, 2000 ticks a case, share 1 ms, p50 and the two runs' p99: as_served (walkers and hordes over a town, a travelling player) 1.83, 2.76 and 2.90; walking over a cold town 2.57, 2.82 and 2.95; falling there 2.50, 2.78 and 2.66; 373 warm turns in one tick 16.15, 16.68 and 16.66; the dearest tick found 17.06, 17.36 and 17.30. A step of a way costs 2.5 µs at p99 and is not charged. All lines: far-turns-rob1.txt among the shelf's briefs.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
