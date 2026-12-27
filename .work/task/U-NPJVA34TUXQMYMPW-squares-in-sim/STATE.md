---
phase: initialize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - A replay with slow workers gives the same world and the same moves for players, far mobs and hordes, and in builds for tests a square made on the simulation's thread is a panic
  - Eight who join at once and far apart stand on ground within the time a request for a seat lives, on the reference machine under the server's own load, and no square is late
  - 'Nothing in the simulation reads or edits ground in a square that is not there: shown for a body that falls where four squares meet, one that turns back and forth at a border, a far mob after a restart, and a join given up while it waits'
---

# task/squares-in-sim

## Purpose
The server's simulation reads the new ground's squares through the table and never makes one itself, so that no worker's speed gets into the world.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
The design's steps 4 and 5a to 5c (squares-on-new-ground.md among the shelf's briefs): the gate, start and placement and edits, residency and the drop, the far mobs. Begins after task/square-table is in task/building-plans.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] - [ ] backlog: to settle in this step: ChunkStore::sliver_block (task/rock-ground) reads the map square when a hunter strikes a sliver whose owner is gone, and counts on the square of a held chunk being ready. Once squares can leave the table, it answers None there and the hunter finds nothing to strike: keep the square as long as its chunks are held, or test that case.
