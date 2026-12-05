---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-05
success_criteria:
  - A client that moves its camera wants the chunks around the new position and un-wants those left behind; the server unsubscribes it from them and cancels their pending work
  - The replica recycles chunk and mesh slots by distance under a fixed high-water, and its tables live in the session block inside the footprint
  - A scenario test walks a view in a straight line and its footprint holds, with no allocation after the session block is frozen
  - The walk is measured on rob1 against the budgets, and the Harvest carries the perf line
---

# slice/interest

## Purpose
Slice 6a2 of shared-world's plan: the view follows the camera. A client that moves un-wants what it leaves and the server stops sending it; the replica recycles chunk and mesh slots by distance under a fixed high-water, with its tables in the session block (B-NM7PKKTUHM2WPBKO).

## Scope
In:
- An un-want message for chunks and for columns; the server unsubscribes and drops the answers it was still making for them, so the paced stream carries only what is wanted.
- The replica gives up a chunk: per-slot cancel of its job, its slots, mesh pages and columns recycled, entries and column records reused.
- The view follows a centre the client sets: the replica wants the window nearest first and, at its high-water, gives up the farthest chunk outside it.
- The replica's tables carved from the session block, inside the footprint, under the allocation test.
- The client sets the centre from its camera; a scenario test walks a straight line.

Out:
- The workers' scratch in the process block: stays with B-NM7PKKTUHM2WPBKO.
- Per-worker rings: only if the measurement shows the queue contending (D-AHGQ7ATNXARUGNTS).
- The 128 m view, coarse far meshes, slots derived from the view: slice 7.

## Context & constraints
- The replica's entries and columns only ever grow today, and a slot is reused only when its chunk is replaced (`core/src/replica.rs#Replica`).
- The server's subscriptions only grow until the seat is vacated (`server/src/sim.rs`).
- Playing allocates nothing (D-PSG42SGCEEZ762OS, D-VJ4AJBXXRDPTBKNA); no main-thread system passes 3 ms while chunks arrive (D-CBCY4M2MH23FPM7A).
- Code is written on branch `slice/interest` in `.claude/worktrees/interest`; this record is edited on main only.

### Origin
Promoted from backlog: B-A5F2GN3MT54BPDXG Per-worker rings, per-slot cancel and un-want, once a client can drop a chunk

### Notes
The world slice keeps one mutex-and-condvar job queue and only a session-wide cancel, a departure from D-AHGQ7ATNXARUGNTS's per-worker rings; jobs of 60 to 1000 us on rob1 are far from contending. A refused chunk also stays in the client's window for good. When the client can un-want or reprioritise chunks, add per-slot cancel, an un-want message, and rings if a measurement shows the queue contending.


## Next
Protocol and server first (un-want, unsubscribe, dropped answers), then the replica's give-up and recycling, then the view following a centre, then the tables in the block, then the client and the straight-line scenario, then rob1.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-05 initialized
- 2026-12-05 phase initialize → execute
