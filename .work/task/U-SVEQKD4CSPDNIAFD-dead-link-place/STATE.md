---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - 'A test written first and seen to fail on main: at a full server, a player whose link died without a goodbye takes their session over at once'
  - A stranger past the player count is declined as full at the seat check, tested
  - Connections are bounded by capacity.players + capacity.joins_in_flight; D-LXIQ4QTCORFCS2HI is superseded by a decision of that bound
  - check, analysis and timeout 10m mise run test pass on the branch tip
---

# task/dead-link-place

## Purpose
A player whose link died must be able to take their session over at once, even at a full server (D-PGXHPDFUMPM7NPDX). The owner chose spare connection places for this, sized by `capacity.joins_in_flight`.

## Scope
In:
- Connection places sized `capacity.players + capacity.joins_in_flight`, named once (`ServerCapacityContent::connections`). This covers the server's semaphore, quinn's waiting attempts, and the refusal's log line and docs.
- A dead-link test peer (`test_peers::join_and_vanish`), which goes dark without a close.
- Fail-first tests: the bound as a module test, and the dead-link takeover and the stranger's seat-check decline in the reworked full-server handshake scenario.
- The tests that encode the old bound: `queued_connections_give_back_...`, `cache::a_fetching_client_holds_a_connection_but_no_seat`, and the harness's C-client full-server run.
- D-LXIQ4QTCORFCS2HI superseded at finalize (text in DESIGN.md).

Out:
- Telling a joining client the server is full before its content stage (a backlog candidate).
- Any change to the seat check or the sim's takeover, which already decline and supersede as needed.

## Context & constraints
- Where it happens: `server/src/server.rs#accept_sessions` takes a place (`Active::take`) before the handshake. The seat check (`server/src/session.rs#join`, `server/src/sim.rs#Sim::admit`) declines `Full::Seats` and supersedes a seated session of the same key. The takeover path is from task rejoin-seat (U-4CCJ5T4OA3TKCWB2) and keys' takeover. `until_superseded` closes the old connection.
- The cornerstone D-PSG42SGCEEZ762OS must keep holding. The place pool is a semaphore sized from declared capacities and holds no storage, so the block's bytes must not change (`server/src/block.rs` `CAPACITIES` test).
- These must stay true: D-76SZGSFVJWX72H5A (a place is freed before the connection closes), D-KYR4DJWGXA6T6D4N (the patience from arrival), and D-WKXBE4UQWRSC7MZS (a decline names the true reason).
- Adding a test: a module test first. The server-level test reworks an existing scenario rather than adding a server, and its `servers.txt` line moves under "since 2026-12-10" with a reason. No wall-time asserts.

### Origin
Promoted from backlog: B-QDQDREYDYFAKGPN6 A player whose link died cannot take their session over at a full server

### Why
A session whose link dies without a goodbye keeps its connection place until the idle timeout. At a full server, the same player's reconnect is refused before the server knows who they are, so the player cannot take their session over at once, as D-PGXHPDFUMPM7NPDX promises. Letting them in means allowing more connections than players, which bounds serving tasks differently than D-LXIQ4QTCORFCS2HI does. That is the owner's capacity call.

### Done-when
- the server admits connections up to `capacity.players + capacity.joins_in_flight` (the owner's choice, spare places), and a player whose link died takes their session over at a full server at once
- a stranger past the player count is declined as full at the seat check
- D-LXIQ4QTCORFCS2HI is superseded by a decision of the new bound on serving tasks

### Notes
- Sheet: drive-calls/2026-12-14-rejoin-seat.ask.json on the shelf, question dead-link-place.
- Found in task rejoin-seat (U-4CCJ5T4OA3TKCWB2), which fixed the orderly-end case.
- Question moved to sheet /opt/coding/share/mork/drive-calls/2026-12-15-owner-gates.ask.json (dead-link-place), with a reserve option and the 10 s lockout stated; sheet 2026-12-14-rejoin-seat closed.
- Owner, 2026-12-15, sheet 2026-12-15-owner-gates (dead-link-place = spare-places): let them in; allow capacity.players + joins_in_flight connections, so the player takes their session over at once and strangers past the player count are declined as full at the seat check; D-LXIQ4QTCORFCS2HI is superseded (DESIGN.md: several decisions lean on its bound). This line is the lead's paraphrase of the owner's answer, not a quote.


## Next
close: every Harvest item is ticked and CI is green on the branch and on main.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Baselines before the first change (build host, unmeasured): `mise run check` 22 s of its 60 s budget; `mise run analysis` 10 s of 60 s.
- Fail-first, on the unchanged production code:
  - `server::tests::connection_places_are_the_seats_and_the_joins_in_flight` panicked at its fourth `Active::take` ("a place"): the places were `players` (3), not 5. Passes after the change.
  - `scenarios::handshake::a_full_server_takes_back_a_player_whose_link_died_declines_a_stranger_at_the_seat_and_gives_a_freed_seat_again` aborted at the returning player's `enter`: "the server declined the join: ServerFull" (left Declined, right Connected), the refusal before the handshake. Passes after the change, with `sessions_replaced == 1` and `sessions_ended_lost == 0` under an idle timeout of twice the hang guard, so the dead session was superseded, not waited out.
- Changed with the bound, not fail-first: `queued_connections_give_back_their_places_on_their_arrival_deadline` (takes `connections() - 1` queued), `cache::a_fetching_client_holds_a_connection_but_no_seat` (extra is `Connected`, the fetcher declined with the seats detail, 3 sent), the harness client-test scenarios 7 and 11 (two sessions; "every seat is taken: capacity.players is 1" on the client, "declined by the server for server_full" on the server, `Sessions { started: 2, clean: 0, declined: 1, lost: 1 }`).
- The block's bytes are unchanged: the `CAPACITIES` test and `every_capacity_changes_the_declared_bytes...` pass as they were.
- At the branch tip after code review (build host, unmeasured): `timeout 10m mise run test` passed, the suite 93 s of its 151 s budget, time not judged; `mise run check` 9 s of 60 s; `mise run analysis` 10 s of 60 s; `dev-proc check` ok.
- Code review: no Must; S1, S2 and the nits applied in 8c2ce9c7.
- Merged on main as f85d70e5. On the merged result: `mise run check` and `mise run analysis` pass; `timeout 10m mise run test` passes, the suite 99 s of its 151 s budget (build host, unmeasured).
- CI: branch run 49595147877 success (linux, windows, windows-run); main run 49595994749 on f85d70e5 success (linux, windows, windows-run).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: supersede D-LXIQ4QTCORFCS2HI with "Connection places are the seats and the joins in flight; the network peak is a regression check" (`record decision … --importance structural --supersedes D-LXIQ4QTCORFCS2HI`, recorded on main by the lead). Its Decision, Why and Consequences are in DESIGN.md. → D-YQ7DUUPOZY6J7B5R
- [x] backlog: a stranger at a full server is handshaken and may fetch the whole content before the seat check declines it. Telling it the server is full earlier (at the announcement, or before the content stage) would save that bandwidth. → B-FAF4YASKH62RQNCG
- [x] perf: the serving tasks' bound rises from `players` to `players + joins_in_flight` (8 to 16 at the default content), all of it outside the block: about 8 × ~390 KiB more of per-connection heap in the worst case (quinn's windows, TLS, the task, `Session`'s buffers, the incoming buffers). The block's bytes are unchanged and the one-connection network peak check is unaffected. Fill in what the suite's times show. → the heap is in D-YQ7DUUPOZY6J7B5R's Consequences; the suite took 93 s at the branch tip and 99 s on the merged result, of 151 s, both on the unmeasured build host, so not judged.
- [x] process: an FFI panic aborts the scenarios binary rather than unwinding, so a failing scenario ends the process at its first assertion. → dropped: the abort is by design (D-4SQBHPR4NLSROU5T), nextest runs one process per test (D-LBWFFPODJ6TRMWGB), and L-EDBQ3FABVUVCSD5K already says what it means for running a binary directly.

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
- 2026-12-15 design written (DESIGN.md): spare places named `connections()`, a dark test peer, fail-first module test and reworked full-server scenario
- 2026-12-15 design review 1 applied: the harness full server takes two sessions, the dark peer drops its own idle timeout, the scenario waits for the cross-thread releases, and the per-connection cost is named
- 2026-12-15 coded: `connections()`, the semaphore, quinn's waiting attempts and the refusal's log line follow it; `join_and_vanish` over a cuttable socket; the module test and the reworked full-server scenario seen failing first; the old-bound tests changed
- 2026-12-15 phase execute → finalize
- 2026-12-15 code review (Opus reviewer): no Must; S1, S2 and the nits applied in 8c2ce9c7
- 2026-12-15 merged on main as f85d70e5, merge 3 of 3 since the review at 91df1eee; review 57 taken; main CI 49595994749 success
- 2026-12-15 harvested: D-YQ7DUUPOZY6J7B5R supersedes D-LXIQ4QTCORFCS2HI; backlog B-FAF4YASKH62RQNCG; the FFI-panic process note dropped
