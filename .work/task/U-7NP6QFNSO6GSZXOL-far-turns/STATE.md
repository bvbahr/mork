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
1. The bench, on today's code (being built): ticks of far turns over a cold town, walking and falling, and each kind of work timed by itself. No change of behaviour.
2. Its run on the reference machine. If today's code holds 1 ms in the dearest tick, only the weights are mended.
3. Otherwise a short design of the count and of a turn that goes on over ticks, reviewed before it is built.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
