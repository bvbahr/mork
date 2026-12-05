---
phase: finalize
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
Finalize: every criterion has its evidence; close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: Unwant and UnwantColumn (protocol 8); server/src/sim.rs test what_a_client_lets_go_is_followed_no_longer_and_its_answer_is_dropped_where_it_is; scenario server/tests/interest.rs a_chunk_let_go_is_followed_no_longer (server's followed counts fall to what the client wants, an edit of the chunk let go reaches nobody); the C client looks from its camera's chunk (client/src/visit.c, window_main.c). Commits 975b868, 20e2de7, d654716.
- Criterion 2: replica::Tables laid in the session block and measured by the code that lays them (1754112 of the shipped session's 22136064 bytes); look_from wants nearest first and lets go the farthest outside the window; core tests the_window_follows_the_view_and_lets_go_the_farthest_when_it_is_out_of_room and jobs_under_way_for_what_is_let_go_give_back_all_they_held (chunk, mesh, column and edit jobs orphaned with a real worker; every slot, page, pin and record back). Commits 20e2de7, 7a9b310.
- Criterion 3: server/tests/interest.rs a_view_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing: a view of 125 chunks walked 24 chunks then leapt 40 windows; 2387 pumps made 0 allocations, the server's sim and generation threads 0; most held 150 chunks of 150, 61 columns of 63, 977 pages of 2048; the server follows what the client wants at the end. Suite: 95 s of 120, all green: http://192.168.9.21:8766/_/s/7ppsmonluq
- Criterion 4, rob1, build 49f4d725f7 (world run, release, stamped): the shipped view of 2197 chunks drawn 2.53 s after it was asked for; walked 6 chunks at 30 frames each (16 m/s, three times walking pace): every chunk of the view drawn when each step ended; pump p99 0.96 ms, max 1.80 ms (share 3 ms); mesh jobs p50 0.69 p99 3.6 ms; peak 651 kbit/s (burst 8000); tick work p99 0.28 ms (budget 8): http://192.168.9.21:8766/_/s/ylxlt4nt3c . Frame run, windowed, gates held: pump p99 1.1 ms max 1.5 ms, frame CPU p99 2.5 ms, GPU p99 7.7 ms, connect-to-playable 2.60 s, session block 22163264 bytes: http://192.168.9.21:8766/_/s/meli2sihfa . 7a9b310 after it changes tests, a stats counter and a refusal flag only.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: the client says where it looks from, the core decides which chunks to hold → D-KFVSEX4SLQPSYIIH
- [x] learning: a path that needs a job under way is tested between its request and the next pump → L-6BJHSJJUJPFA7BLR
- [x] backlog: room beyond the shipped window, so a step back fetches nothing → B-KNPYPSBAFAV4TXTJ
- [x] backlog: per-worker rings only if the queue is measured contending → B-V6FXPYTWGAF4PKO4
- [x] backlog: the stats walk the view's chunks each pump → B-GXIFE3EKHV7Z4ABY
- [x] backlog: the workers' scratch still on the heap → stays B-NM7PKKTUHM2WPBKO, noted there
- [x] commit: protocol 8 and C API 9; MorkWorldStats.chunks_wanted is now what is wanted, not what was ever asked for
- [x] perf: done: wants and let-gos bounded to 32 a pump; the farthest chunk found over a compact list of places, not the entries; dropped answers are neither built nor sent; orphaned jobs cancelled per task; on rob1 the shipped view walked at 16 m/s keeps every step drawn with the pump at 0.96 ms p99 and 1.8 ms max of its 3 ms, 651 kbit/s peak of 8000, tick 0.28 ms p99 of 8; the frame run's gates hold. Not done: per-worker rings, running counts for the view's stats, room beyond the window. Gaps: a step back or a vertical step refetches a slab (B-KNPYPSBAFAV4TXTJ), the stats' walk of about 10 us a pump (B-GXIFE3EKHV7Z4ABY), the one job queue (B-V6FXPYTWGAF4PKO4); all marked performance work

## Log
- 2026-12-05 initialized
- 2026-12-05 phase initialize → execute
- 2026-12-05 phase execute → finalize
