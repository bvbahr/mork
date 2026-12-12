---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - the cause of the clean-link refetches under load is found and named in Evidence, with the log that shows it
  - 'the roof check no longer fails under host load: the refetch is fixed if it is a bug, or the count becomes a reported roof.clean.column_refetches figure (D-XZPKTZAKR3B25SHE: no slack, no rerun)'
  - mise run test passes, and the roof test passes 20 of 20 while the suite runs beside it
---

# task/roof-refetch

## Purpose
Find why the roof world test's client refetches columns on a clean link under host load, and end the flake the measured way

## Scope
In: the roof test's clean-link refetch and delta checks (server/tests/world.rs, `roof::World::lay_and_lift`)
Out: the server's outbox and the replica's refetch, which work as designed

## Context & constraints
The server's outbox drops a datagram it has no room for, and the digests make the loss good (`Lane::outbox`); D-XZPKTZAKR3B25SHE moves a check that flakes to a measured figure, never slack or a rerun.

### Origin
Promoted from backlog: B-TTSVHDLKAKABMINS The roof world test refetches columns on a clean link under host load

### Why
`roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again` (server/tests/world.rs:925; its clean-link check in `roof::World::lay_and_lift`, :903) failed twice at load average about 41 with what now reads "the client fetched {n} columns again" (17, then 15, not 0), passing on each rerun; logs /scratch/agent1/mork/U-UVD73EANMUOS64WU-test-roof-fail.log and -fail-2.log. A test that flakes under load costs every merge a rerun and hides a real refetch. Either the client legitimately refetches when ticks slip (the test's premise is wrong) or a digest race refetches (a bug). Seen by task/digest-gate U-UVD73EANMUOS64WU.

### Notes
- This check is none of the empirical margins D-XZPKTZAKR3B25SHE names, and its rule holds: "One that flakes moves to a measured figure; it gains no slack". Fix it as the walk's stalls were, as a reported `roof.clean.column_refetches` figure or a wait ordered by events, not by slack or a rerun. Since task/roof-phase the same check runs inside `scenario::world`, where a failed check breaks the measured run (tools/harness/src/scenarios/mod.rs#world_figures). Overarching review 36, finding 4.
- 2026-12-12: a third time on main ac8e500d (the join-split merge), 19 refetches and 4918 deltas applied for 8193 edits, at load average about 30; passed 3 of 3 alone at once. Log: /scratch/agent1/mork/U-SIZEWKKV65V2NFZN-merged-test.log. Its join-split change does not touch the roof's path (open still waits for every chunk meshed).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
- Cause: the lost deltas are datagrams the server could not queue or deliver under host load, and a gap in a column's deltas has the client fetch the column again, by itself or by a digest (core/src/replica.rs#on_column_edit, server/src/sim.rs#send). Reproduced at load average about 28 with the suite running beside: the failing run (applied 5774 deltas, fetched 15 columns again) had 27 datagrams dropped. That counter holds every failed outbox push, ticks and digests too, so the log shows outbox overflow beside the failure, not which messages were lost or an exact account of the 2419 edits without a delta. Log: /scratch/agent1/mork/U-5LWE6ADEWBVUADWS-loop-1.log (run with the FAIL).
- Refetching after a loss is the protocol working (`Lane::outbox`: "what a lost one costs digests repair"), so the test's premise, that a clean link loses nothing, was wrong.
- Fix: `roof.clean.datagrams_dropped`, `roof.clean.column_refetches` and `roof.clean.column_edits_missed` are reported figures, judged nowhere; the check that the client never applies more deltas than there were edits stays.
- After the fix a run with drops passed and reported them: 34 datagrams dropped, 20 refetches, 583 edits missed (/scratch/agent1/mork/U-5LWE6ADEWBVUADWS-loop-3.log).
- Roof test 20 of 20 beside the suite, twice (loop-2, loop-3); `timeout 10m mise run test` passes (suite-3.log, 126 s of 151 s, not judged: build host).
- `mise run check`: every step passes; it overran its 60 s budget at 144 s, in shell analysis (51 s) and clippy (56 s plus 14 s), as the check-headroom task knows.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: a "clean link loses nothing" premise does not hold for datagrams: QUIC may lose, reorder or evict them even on a clean link, and the server's outbox drops them under host load, so a test that counts repairs on a clean link flakes unless it is a reported figure; the outbox's drop count proves no delivery either → L-WSVEY3N6VL7LSZIF
- [x] backlog: should the outbox's depth let a tick's 24 edits' datagrams through when the network task is late, or is dropping and repairing the intended price at load (owner call: capacity.outbox) → B-AWEQFBBJFWFMBFGA
- [x] perf (closing commit): no performance surface beyond three reported figures; no gaps left

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 cause found (outbox drops), the roof's clean-link counts become figures
- 2026-12-12 merged (f6ac250b), merge CI 48930590087; harvested
- 2026-12-12 phase execute → finalize
