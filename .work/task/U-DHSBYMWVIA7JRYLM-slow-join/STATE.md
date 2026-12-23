---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - A joined client opened to play keeps loading for as long as chunks still arrive, and still gives up on a server that has gone silent
  - A scripted run keeps its bounded wait
---

# task/slow-join

## Purpose
A player on a slow machine, or with a far view, gets into the world however long it takes to load, as long as it does load.

## Scope
In: when the client's visit gives up while its view loads.
Out: how fast the view loads, what is drawn meanwhile, and the server's own patience with a joining client.

## Context & constraints
The bound on a scripted run stays: a harness run that hangs must end. Reads of time stay out of what a test claims.

### Origin
Promoted from backlog: B-Z3CN6LXDRQVYOHLL A slow machine's join is given up while its view still loads

### Why
A client opened to play fails its visit with "timed out" when the whole view has not settled within `visit.timeout_ms` (30 s, content/local/client.ts) of the join, although the player is joined and chunks still arrive. Seen on 2026-12-21 at c006e6b0 with a software renderer on a loaded host: 20121 of 23680 chunks held when it gave up. A weak laptop, or a larger view distance, would meet the same limit.

### Done-when
- A joined client opened to play keeps loading for as long as chunks still arrive, and still gives up on a server that has gone silent
- A scripted run keeps its bounded wait

### Notes
- `client/src/visit.c#visit_step` holds the limit; the wait ends once the visit has heard its ticks, which it counts from the settle.


## Next
Merged; harvested and closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 76f1b8bd: once joined, a client opened to play is limited by the time without a chunk more held, not by the whole wait; scripted runs keep theirs (visit_test.c: play_loads_while_chunks_arrive, play_gives_up_on_a_silent_server, a_scripted_wait_is_bounded, each seen to fail with its fault). check, analysis and the suite pass (2121, 22 skipped, 188 s on a busy host). Not run again: the slow join of 2026-12-21.
- Review of 76f1b8bd: OPEN 2, both hold. High: chunks_resident is net, so chunks let go and come in one pump hide an arrival. Medium: the tests' go_by wraps on a host just booted, and leaves real-time margins. One fix round is under way, then one verification.
- Fixed in d1e6b14e and bedf9108: progress is judged by chunks_taken_in, a count that only rises, and the tests no longer rest on the host's clock. check, analysis, the suite (2122, 22 skipped) and mork-capi (250) pass; the verification says MERGE, no findings (shelf briefs/slow-join-review-2-result.md).
- Merged as 91db3d58 (branch 1a15bdc6, CI 51335359751 green on its second attempt, the first stopped by a slow package mirror; main's CI 51343398908 green).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a client opened to play is given up on only after a whole limit without a chunk taken in; ticks and meshing are no progress, and scripted runs keep a bound on the whole wait
- [x] backlog: a joined visit that times out cannot be tried again and does not give its seat back; and before the join, the content's fetch included, the limit is still on the whole wait
