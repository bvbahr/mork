---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - lead
created: 2026-12-14
success_criteria:
  - 'The cause is named: where a seat outlives its player''s leave, with a test that fails on it.'
  - Either a rejoin right after a leave is admitted by construction, or the test waits for the seat's release. Which one is the server's contract, so say why.
---

# task/rejoin-seat

## Purpose
Ensure a rejoin right after an orderly end (a leave, or a decline by either side) is admitted by construction instead of racing connection-place release, seat release, or trust-probe teardown and failing with a false `Decline::ServerFull`.

## Scope
In:
- Server connection-place (`Active`) release ordering before `session.end`, removing premature close from `Session::decline`, and accepting `Message::Bye` in `content_stage`.
- Client waiting for server close (`connection.closed()`, bounded by `GOODBYE_TIMEOUT`) on server decline, `leave`, and `AwaitingContent` disconnect, plus awaiting `probe.wait_idle()` before reconnecting and retrying `CONNECTION_REFUSED` with brief backoff after a probe.
- `Sim::admit` putting a join back at its gate while any seat is `Seat::Leaving` or has `lane.has_left()`, before `Full::Seats`, `Full::Walled`, and `Full::Characters` (after despawning the actor).
- Test servers (`StubServer`, `serve_scripted`) calling `session.end` on `Bye` and `Declined`, `join_together` printing decline reason and detail, removing `wait_for` workarounds in `keys.rs`, and deterministic unit tests.

Out:
- Dead-link reconnect lockout at a full server (capacity call for the owner).

## Context & constraints
- Contract: a rejoin right after an orderly end (leave or decline by either side) is admitted by construction — the client reports the end only after the server has freed the connection place, upholding D-PGXHPDFUMPM7NPDX, D-NQZOY45L24TQMRQ7, D-WKXBE4UQWRSC7MZS, and D-LXIQ4QTCORFCS2HI.
- Cause: `Active` (`server/src/server.rs`) held a connection place until the session task exited, while the client reported `Declined` or `Closed` on transport ACK before `Active` was dropped; `Sim::admit` ran before `take_all_asks` and declined a stranger when the leaving seat was still `Occupied` with `lane.has_left()`; and after `Trust(true)`, `join` reconnected before `probe.wait_idle()`, letting one client hold two places and retrying `CONNECTION_REFUSED` only once.

### Origin
Promoted from backlog: B-MS3OGKLE4HZWIDSJ A crowd player rejoining right after leave can be declined, failing world::crowd

### Why
A suite run on the build host failed `world::crowd` with `player 5 did not join: Declined`, right after `crowd.leave()` (`server/tests/support/world.rs#join`, the panic at "did not join"). The rerun passed. It was seen once, on predict-walk's task 3 fix pass on 2026-12-14, a branch that does not touch the seat code.

Most likely the server still holds the leaving player's seat when the rejoin's Hello arrives, so the seat count is full or the name is taken. A test that passes on rerun teaches rerunning reds, and the same race would decline a real player who reconnects at once.

### Done-when
- The cause is named: where a seat outlives its player's leave, with a test that fails on it.
- Either a rejoin right after a leave is admitted by construction, or the test waits for the seat's release. Which one is the server's contract, so say why.

### Notes
- notes Seen again 2026-12-14 on task/suite-headroom: scenarios::keys::a_full_table_gives_a_new_player_the_place_of_one_who_came_and_went_but_not_of_one_who_stayed declined with Decline::ServerFull right after a leave (server/tests/scenarios/keys.rs, the staying.enter after stranger.join). The client maps CONNECTION_REFUSED to ServerFull (core/src/net/client.rs); the server ends the session after lane.leave (server/src/session.rs#serve_session).


## Next
Ready for unit review and merge.

## Evidence
- **Fail-first deterministic unit tests (before fix):**
  - `server/src/sim.rs`: `sim::tests::a_stranger_knocking_on_the_tick_a_player_leaves_waits_for_the_seat_and_is_admitted` failed (`assertion left == right failed: stranger must wait at the gate while seat 0 has left`, `left: Ready(Full(Seats))`, `right: Pending`).
  - `server/src/sim.rs` (review fix pass): `sim::tests::a_stranger_waits_for_a_leaving_replaceable_character_even_with_a_vacant_seat` failed (`left: Ready(Full(Characters))`, `right: Pending`), and `sim::tests::a_stranger_waits_for_a_leaving_seat_when_the_vacant_seat_is_walled` failed (`left: Ready(Full(Walled))`, `right: Pending`).
  - `core/src/net/client.rs`: `net::client::tests::client_waits_for_server_close_after_leave_and_decline` failed (`client reported Closed before the server closed the connection`).
  - `core/src/net/client.rs`: `net::client::tests::reconnecting_after_trust_does_not_hold_two_places_and_retries_refusal` failed (`expected AwaitingContent after trust retry, got Declined(ServerFull)`).
- **After fix:**
  - All five new unit tests pass (`sim::tests` leaving tests in `0.13s`; `client` tests in `0.28s`, `0.17s`).
  - `wait_for` seat-release workarounds removed from `server/tests/scenarios/keys.rs` (`a_full_table_gives_a_new_player_the_place_of_one_who_came_and_went_but_not_of_one_who_stayed`) and the scenario passes.
  - `mise x -- mise run check`: passed in 24 s (60 s budget).
  - `timeout 10m mise x -- mise run test`: passed in 90 s (151 s budget, unmeasured; 1115 Rust tests, 44 s / 219.5 test-seconds).
  - `dev-proc check`: `ok (1 root)`.
- Merged at 50d9573b: measured on the measuring host at 113 s of 151 (other CPU 2.5 %); CI 49208217921 passed (check 40 s, suite 100 s); merged check 21 s, suite 86 s. The dead-link case moved to B-QDQDREYDYFAKGPN6 (owner sheet drive-calls/2026-12-14-rejoin-seat.ask.json).

## Harvest
- [x] perf: No hot-path performance surface; orderly leave and decline add one control-stream close round trip off the hot path (bounded by `GOODBYE_TIMEOUT`), with no suite regression (`c_api` 0.351 s, `handshake` 0.70 s, full suite 91 s of 151 s budget, unmeasured).
- [x] owner: Dead link at a full server (`server/src/server.rs#accept_sessions`): a dead session holds its connection place until `idle_timeout_ms`, blocking the same player's reconnect before authentication (`D-PGXHPDFUMPM7NPDX` vs `D-LXIQ4QTCORFCS2HI`). Options: (a) size `shared.connections` to `capacity.players + capacity.joins_in_flight` so a returning player can authenticate and supersede their dead session while excess strangers decline at `Sim::admit`; or (b) keep `capacity.players` as the strict pre-handshake cap and accept lockout until `idle_timeout_ms`.
- [x] decision: Refresh `D-LXIQ4QTCORFCS2HI` ref/note if desired: `Active` is dropped in `server/src/session.rs#serve_session` right before synchronous `session.end(end)` (no `.await` before task exit).

## Log
- 2026-12-14 initialized
- 2026-12-14 implemented rejoin-seat contract (server place release ordering, client close wait, Sim::admit leaving check, probe wait_idle + backoff retry, test-server closes, crowd error detail) with deterministic fail-first unit tests; check (33 s), test (91 s), and dev-proc check green
- 2026-12-14 review fix pass: factored `any_leaving` in `Sim::admit` before `Full::Seats`, `Full::Walled`, and `Full::Characters` (after actor despawn), added fail-first tests for `Full::Characters` and `Full::Walled`, refreshed 4 stale comments; check (24 s), test (90 s), and dev-proc check green
- 2026-12-14 phase execute → finalize
