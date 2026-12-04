---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The sim runs on its own OS thread at the content's tick rate against a monotonic deadline; an overrun period is counted, not simulated; nothing off the sim thread touches sim state
  - Each client has a fixed input ring and outbox; a full ring pushes back on that client's control stream, a full outbox drops that client's datagrams for the tick, each counted; the peers lock is gone and stats are atomics
  - Joins, leaves, wants and subscriptions are inputs applied at tick boundaries by rotating client slot, then by sequence; a join takes a free slot or is refused with a reason
  - Chunks are generated, hashed and encoded on a fixed pool into per-client answer slots, in place of spawn_blocking
  - One server block is sized at start from server content's declared capacities (8 players at a 128 m view), frozen when start returns, its total stated; running out of a table is a refusal
  - The counting-allocator test asserts no allocation on the sim and generation threads in steady ticks with two clients moving and wanting, no net growth on the network runtime, none across a join and leave that reuse a slot, and a footprint equal to the declared capacities
  - mise run test passes within its budget; the stamped rob1 world and bench runs report tick p99 against 8 ms and the block's total
---

# slice/reshape

## Purpose
The world server takes D-NQZOY45L24TQMRQ7's shape before slice 6b puts movement and edits into its tick

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-MUUEVTDCI6YLCOR6 Reshape the world server to the sim thread, per-client queues and one frozen block

### Why
TODO: the need or problem, and who has it.

### Notes
perf. Before slice 6b, per D-NQZOY45L24TQMRQ7: the sim on its own thread at a fixed wall-clock tick with overruns counted; per-client input rings and outboxes in place of the peers lock, stats as atomics; subscriptions and want queues in the sim, every input ordered at tick boundaries by rotating slot and sequence; a fixed generation pool with per-client answer slots in place of spawn_blocking; one server block sized from new server-content capacities and frozen at start, joins refused when full. Probably a slice of its own; the counting-allocator test from the instruments task asserts the decision's four checks.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Merged as e6b48c6; check and test pass on main, the suite 36 s of 120 s. Quiet rob1 (load 0.35-0.58, stamp of main after the merge): world 9 of 9 pass, tick work p99 0.36 ms (max 0.38) against 8 ms, steady 59 kbit/s; bench 403 ticks 0 missed, tick busy p99 53 µs, lateness p99 0.26 ms; block 22,138,300 bytes for 8 players at 33x33x13 chunks. Earlier runs at load 13 read 1.35 ms; the Opus review measured the sim thread's CPU per tick unchanged between builds. server/tests/allocation.rs: no allocation on the sim and generation threads over steady ticks with two clients walking, wanting and editing, controls for every thread group, none across a leave and join reusing a seat, network heap flat; block.rs checks each capacity changes the declared bytes and the allocation equals them. Tests cover pushback with slow pacing, a leave while pushed back, a full server's refusal and seat reuse, skipped ticks keeping their numbers. Two Opus reviews, the second says merge.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: answer slots owned by phase; a want waits for a free slot; leaving is a lane flag → D-6DMUI2ZACVTNRVOB
- [x] decision: the server's runtime is named apart from the client's — a naming detail the code holds; nothing to record
- [x] learning: a select! guard does not guard its expression → L-OHJ4WUQLL5HVWIC3
- [x] learning: the pacer observes the wire only once an answer is due — held by the pacer's own code and tests; not durable beyond it
- [x] backlog: first edit generated on the sim → B-F6MSKIKCY23PY5YI
- [x] backlog: digests' base hash and desk order are timing-dependent → B-EBJZ2ZFBOV66GKAT
- [x] backlog: join deadline, connection cap, waiting joins uncapped → noted on B-NQ3YZEI32CKFWL4S
- [x] backlog: the wire copy per datagram → noted on B-KW4EBVR2F5X5OMTY; quinn's own allocation stays B-QT3VLXEBVDOZI5X5; tokio and quinn unbounded stays B-7YKVF46JR7RUJEPJ; resident sim chunks stay B-TNUSO73AGY5D2FU2
- [x] process: rob1 is shared with another project's jobs; a run at load 13 read nine times slow, and the stamp recorded the load but nothing judged it → B-AHDLGENGYCIIONZC
- [x] perf: done — the sim and generation threads allocate nothing in steady play, tick p99 0.36 ms on quiet rob1, answers go to the wire without waiting for a tick. Not done — 8 clients streaming at once, first-edit generation on the sim. Gaps — B-F6MSKIKCY23PY5YI, B-QT3VLXEBVDOZI5X5, B-7YKVF46JR7RUJEPJ, B-NQ3YZEI32CKFWL4S, B-KW4EBVR2F5X5OMTY. The block's size waits on the owner's reading of the vertical view (terrain-split sheet).

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
