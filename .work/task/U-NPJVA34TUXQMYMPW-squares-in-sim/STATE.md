---
phase: execute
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
In: the design's steps 4 and 5a to 5c (squares-on-new-ground.md among the shelf's briefs)
- 4, the gate: a held seat asks for its squares, and who comes back waits at the gate until they are there; what a new ground refuses at load; the desk while a seat is held
- 5a, start, placement and edits read the table; the spawn's squares are always there; the edits of a save are restored square by square
- 5b, residency: loads carry their slot, and what the table drops is let go of in one call; an edited chunk always takes `load_ticks`
- 5c, the far sim: far mobs and hordes ask the table first, and a far mob's way ends 16 m from where its turn began
Out:
- what clients ask for beyond the table, and the client's own squares (task/squares-for-clients)
- how a square is made and its room (task/square-table); a limit on the building work content may ask for

## Context & constraints
- Nothing in the world may follow from a worker's speed (D-XTTCPLC6TUQITMYH, D-276Z5EFVMZJ73CIW), and nothing is allocated after the start (D-PSG42SGCEEZ762OS).
- Its branch stands on task/square-table at 64d2797bb, whose review holds the slots and locks to be right; that branch's mends are taken in afterwards. It goes into task/building-plans after task/square-table.
- After each step the readers not yet moved go on with the old store (the design's table in section 8).

## Next
Step 4 is built (89820af8a) and with the reviewer (`briefs/squares-step4-review.md` on the shelf). Then task/square-table's mends are taken in, and 5a.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: to settle in this step: ChunkStore::sliver_block (task/rock-ground) reads the map square when a hunter strikes a sliver whose owner is gone, and counts on the square of a held chunk being ready. Once squares can leave the table, it answers None there and the hunter finds nothing to strike: keep the square as long as its chunks are held, or test that case.
