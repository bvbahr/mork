# Design

## Problem
A session whose link dies without a goodbye keeps its connection place until `idle_timeout_ms`. The connection
places are `capacity.players` (`server/src/block.rs:91`), so at a full server the same player's reconnect is refused
in `accept_sessions` (`server/src/server.rs:351`) before the handshake that would tell the server who they are. The
takeover D-PGXHPDFUMPM7NPDX promises lives in the sim (`server/src/sim.rs:986-990`, `Sim::admit` supersedes the
seated session and puts the join back at its gate) and is never reached. The owner's call (2026-12-15, sheet
2026-12-15-owner-gates, dead-link-place = spare-places): admit `capacity.players + capacity.joins_in_flight`
connections, decline a stranger past the seats at the seat check, and amend D-LXIQ4QTCORFCS2HI.

## Approach
Why this bound works by construction: every seated session holds one place and there are at most `players` of them,
so with no join in flight at least `joins_in_flight` places are free. A returning player therefore always reaches
the seat check, where the existing takeover runs. The seat check already declines a stranger past the seats as
`Decline::ServerFull` with "every seat is taken: capacity.players is N" (`server/src/session.rs:112-136`,
`server/src/sim.rs:999-1005`), so neither the session nor the sim changes.

1. One name for the bound: `ServerCapacityContent::connections(&self) -> u32`, `players + joins_in_flight`, next
   to `mob_room` (`core/src/content/server.rs:367-373`). It returns a `u32`, like the capacities it adds, because its
   users widen it the way they already widen `players`: `as usize` for the semaphore, `u64::from` for
   `incoming_buffer_size_total`. Rewrite the field docs that state the old bound: `players`
   (`:317`, "Simultaneous connections, including handshakes and joins. Also sizes the player seats." becomes the
   seats alone, pointing at `connections()` for the connection places) and `joins_in_flight` (`:321-326`, "Below
   the player cap a connect can wait" becomes below the connection places). Each is `within` `MAX_PLAYERS`, so the
   sum needs no new validation.
2. Size the places from it: `Shared::new`'s `connections: Semaphore::new(capacity.connections())`
   (`server/src/block.rs:91`), and its doc (`:58-60`) names the bound. A semaphore's permits hold no storage, so the
   block's bytes do not change. `Block::bytes` and the `CAPACITIES` test (`:334-353`, "`joins_in_flight` sizes none
   of it") stay as they are. That test is the proof the cornerstone D-PSG42SGCEEZ762OS still holds: the pool is sized
   from declared capacities, and nothing in the block grows.
3. The refusal names the true bound. In `accept_sessions` (`server/src/server.rs:339-362`), the doc says "Refuse once
   every connection place is taken", and the log line becomes `connection refused: every connection place is taken:
   capacity.players is {p}, capacity.joins_in_flight is {j}`. It is still logged once per full spell. It still
   conveys no identity or seat detail, and the client's detail stays "the server refused a new connection"
   (`core/src/net/client.rs:405`).
4. The transport's waiting attempts follow the same count. `server_config`'s `max_incoming` and
   `incoming_buffer_size_total` (`core/src/net/tls.rs:176-179`) use `cap.connections()`, so that a burst of attempts
   the accept loop would admit is not refused by quinn first. Its doc (`:159-160`) stays true.
5. A dead-link peer for the tests: `test_peers::join_and_vanish(address, player) -> Vanished`
   (`core/src/net/test_peers.rs`). It joins as `welcome` does (`:295-306`), then its link goes dark: from then on it
   sends nothing and reads nothing, and it never sends a close, not even when it is dropped. The peer's endpoint is
   opened over a socket that a switch can cut. The coder picks the shape: a small `AsyncUdpSocket` wrapper beside
   `ConditionedSocket`, reached through a `pub(super)` variant of `socket::open` (`core/src/net/socket.rs:77-94`),
   is the expected one. `hello_speaking` (`:261-280`) then takes the endpoint, or a flag to open one, instead of
   opening it itself. Once cut, the socket stays bound, so that the server's sends meet no ICMP unreachable, which
   would end the connection early. Its sends succeed and go nowhere. Its receives read and discard what arrives
   instead of returning `Pending` for ever, so the kernel's buffer does not fill. The peer also sets
   `transport.max_idle_timeout(None)`. QUIC takes the lower of the two sides' idle timeouts, and quinn's default of
   30 s is below `HANG_GUARD` (60 s, `test-support/src/wall.rs:15`). With the default, the server would end the dark
   session at 30 s whatever its content says, and the scenario below could pass without a takeover. No existing peer models this. `join_and_stall` keeps acking, and dropping a peer sends a close
   (L-DWIWCXT426VUQH5J), so the server learns of either at once.

Comments that state the old bound go with it: `server/src/server.rs:205` (`free_connection_places`) stays accurate.
Check the server's other mentions of "connection place" (`server/src/server.rs:364`, `core/src/net/server.rs:290`,
`core/src/net/client.rs:70,805`) and change only those that name `capacity.players` as the count.

## Tests to write first (each must fail on main)
1. Module, no server (AGENTS.md, Adding a test 1), in `server/src/server.rs`'s tests:
   `connection_places_are_the_seats_and_the_joins_in_flight`. With `players = 3, joins_in_flight = 2`,
   `Active::take` succeeds exactly five times and the sixth is `None`. Dropping one frees one. Fails on main at the
   fourth take. Shown: criterion "Connections are bounded by capacity.players + capacity.joins_in_flight".
2. One server scenario covering both player-facing criteria, reworking
   `scenarios::handshake::a_full_server_declines_a_join_with_its_reason_and_a_freed_seat_is_taken_again`
   (`server/tests/scenarios/handshake.rs:66-119`). It has to change anyway: at `players 2, joins_in_flight 1` its
   "refused" client now gets a place. Rename it, for example
   `a_full_server_takes_back_a_player_whose_link_died_declines_a_stranger_at_the_seat_and_gives_a_freed_seat_again`.
   The content is `players 2`, `joins_in_flight 1` (3 places), and `idle_timeout_ms` above `HANG_GUARD` (for example
   `2 * HANG_GUARD`, within `MAX_IDLE_TIMEOUT_MS`). The dark peer gives up its own idle timeout (step 5), so the
   server's `idle_timeout_ms` alone governs. A dead session that was waited out would then take longer than the
   client's hang guard, and could never pass as a takeover. The counters cannot tell the two apart: a session whose
   `playing` ended at the idle timeout after `lane.superseded()` fired is still counted `Replaced`
   (`server/src/session.rs:244-253`). So the timeout above the guard is what makes the phase prove a takeover. The
   phases, in this order so that the dead-link phase is the first to fail on main:
   1. `first` enters, and a `Player`'s key joins through `join_and_vanish`, then goes dark. `seats_taken == 2`.
   2. Dead link. `ScriptedClient::start_as(&player, None).enter(address)` reaches `Connected`. Then
      `wait_for` `sessions_replaced == 1` (as `server/tests/scenarios/keys.rs:198` does) and assert
      `sessions_ended_lost == 0`: the dead session was superseded, not timed out. No wall-time assertion is made
      (Adding a test 4). Fails on main as `Declined(ServerFull)`, "the server refused a new connection". Shown:
      criteria 1 and 4.
   3. Stranger at the seat check. Wait first, with `wait_for`, for `free_connection_places() == 1`. The dead
      session's place is freed by `drop(active)` on a network worker (`server/src/session.rs:66-74`), apart from
      the sim's admission of the returning player, so without the wait the stranger could be refused now and then.
      Then `stranger.reach_content_stage` holds the last place and the join in flight. A
      fourth client's `join` is refused at the transport (`ServerFull`, "the server refused a new connection"), and
      the server logs `connection refused` naming both capacities. Then `stranger.finish_join()` gives `Declined`,
      `ServerFull`, detail "every seat is taken: capacity.players is 2", and `server_log_line` finds the stranger's
      key with "declined by the server for server_full" and that detail. Also `stats.declined() == 1` and
      `stats.connections.len() == 2`. Fails on main already at `reach_content_stage`, which is refused. Shown:
      criteria 2 and 5.
   4. A freed seat is taken again. `first` leaves. Wait for `(seats_taken, free_connection_places()) == (1, 2)`. The
      refused client then joins `Connected` with no decline detail (the existing tail, `:109-118`).

   `server/tests/servers.txt:30`: remove the old name's line and list the new name under "since 2026-12-10" with its
   reason. The old scenario's phase where a connection waits at the join gate is dropped. The module test
   `queued_connections_give_back_their_places_on_their_arrival_deadline` still covers that wait, and its arrival
   deadline. A suggested reason: a full server of two seats and one join in flight, which no shared world is, where
   the refusal past the connection places, a stranger's decline at the seat and a dead link's takeover each need
   every place taken. The unit review judges it.

## Existing tests that change with the bound (not fail-first; they encode the old bound)
- `server::tests::queued_connections_give_back_their_places_on_their_arrival_deadline`
  (`server/src/server.rs:425-447`). It counts permits against `players`: take `connections() - 1` queued and assert
  `0`, then the freed count. Keep the name, which D-KYR4DJWGXA6T6D4N refs.
- `scenarios::cache::a_fetching_client_holds_a_connection_but_no_seat` (`server/tests/scenarios/cache.rs:403-421`).
  The extra client now gets a place and takes the seat the fetching client does not hold, so `extra` is
  `Connected`. The fetcher's `finish_join` is declined `ServerFull` with the seats detail. `sent` becomes 3 (the
  extra fetched too). The test's point (a fetching client holds no seat) is stated more strongly, and the name stays.
- The C client's harness run, `tools/harness/src/run/client_test.rs`, scenarios 7 and 11 (`:380-426`, `:556-561`).
  The unseated client on the one-seat server now reaches the seat check. Its log carries "decline detail: every
  seat is taken: capacity.players is 1" instead of the refusal. The server's log carries its "declined by the server
  for server_full" line instead of "connection refused: capacity.players is 1". `full_server.end` expects
  `Sessions { started: 2, clean: 0, declined: 1, lost: 1 }`. The server must also be started for two sessions:
  `ctx.start_server("full", 1, …)` (`:394`) becomes `2`. Its second argument is `--sessions`. The server stops once
  that many sessions have ended (`server/src/session.rs:74-76`), and a decline counts as ended
  (`server/src/stats.rs:520-530`). At `1`, the stranger's decline would stop the server, cutting off the seated
  player and scenarios 8-10. The scenario-7 comment (`:380-381`) says the server serves one seated session and one
  declined. Confirm that the headless client's first join there
  trusts and reconnects as on the other servers. This runs on CI's windows-run too.
- `server/tests/support/world.rs` (`Crowd`, `:458-462`, `:535-541`) reads the free places relative to its start and
  needs no change. Rerun it.

## D-LXIQ4QTCORFCS2HI
It is structural, not a cornerstone. Several decisions lean on its bound (D-76SZGSFVJWX72H5A, D-KYR4DJWGXA6T6D4N), and
the owner has already made the call, so it is superseded, not amended in place. Its Decision sentence ("Player
capacity bounds active serving tasks") is the thing that changes. At the unit's finalize, run `record decision
"Connection places are the seats and the joins in flight; the network peak is a regression check" --importance
structural --supersedes D-LXIQ4QTCORFCS2HI`, with the old `read_if` lines plus "you change what a full server tells
a joining player". Refs: `server/src/server.rs#accept_sessions`, `server/src/server.rs#Active`,
`server/src/block.rs#Shared`, `core/src/content/server.rs#ServerCapacityContent`, `server/src/session.rs#serve_session`,
`core/src/net/tls.rs#server_config`, `server/tests/scenarios/handshake.rs#<the scenario's new name>`, and the old
decision's two measurement refs.
Per AGENTS.md (Where unit records are edited), a decision is written on main by the lead, from the text the Harvest
carries. The new decision says:
- Decision: connection places, `capacity.players + capacity.joins_in_flight`, bound the active serving tasks. A task
  holds its place from before the handshake until just before its session closes the connection
  (D-76SZGSFVJWX72H5A), independent of the join gate and the seats. A refusal before authentication conveys neither
  identity nor seat detail. A connection past the seats is declined as full at the seat check, which names the
  seats. The transport's waiting attempts are bounded by the same count. The network-worker high water is a
  regression check, not a quota.
- Why: seated sessions are at most `players`, so with no join in flight a returning player always finds a place and
  reaches the takeover (D-PGXHPDFUMPM7NPDX). A player whose link died is not locked out until `idle_timeout_ms`. The spare places are sized by `joins_in_flight` and not by a new setting, because every connection beyond
  the seats is a joining one and that capacity already prices them (owner, 2026-12-15, spare-places over a
  reserve). The listener still refuses before the handshake, so excess attempts cost no TLS.
- Consequences: a stranger at a full server is handshaken, announced and may fetch the content before the seat
  check declines it. That costs at most `joins_in_flight` at a time, each within the D-KYR4DJWGXA6T6D4N patience, and
  it counts as a session started and declined. Joining connections can still take the spare places. A returning
  player who arrives while they are all taken is refused until one frees, within that patience. No pool in the
  server block follows the connection count (`server/src/block.rs:84-118`). The per-connection heap outside it now
  scales with `players + joins_in_flight`. That heap is the named exception of D-NQZOY45L24TQMRQ7, bounded from
  content: quinn's state within the send, receive and datagram windows, the TLS handshake, the serving task,
  `Session`'s buffers, and the transport's incoming buffers, `connections() × receive_bytes` in total. Draining
  after close stays outside the count, and the worker-group measurement still cannot cap third-party allocation
  (B-HFQL4VYHNZAJF3MU).

## Alternatives considered
- A reserve of places for returning players (one place held back for keys with a seated session): a key is known
  only after the handshake, so the reserve still has to admit the handshake first. It differs from spare places only
  in sizing, and it adds a setting. The owner chose spare places.
- Keep `players` as the cap and accept the lockout until `idle_timeout_ms`: this contradicts D-PGXHPDFUMPM7NPDX ("a
  session left on a dead link must not lock its player out").
- A dead link made by dropping the peer's runtime with its handles leaked: it depends on quinn's drop behaviour, not
  on something the test states. The cut socket says what it models.
- Leave quinn's `max_incoming` at `players`: then a simultaneous burst could be refused by the transport below the
  bound the accept loop enforces, so two bounds would disagree.

## Risks & open questions
- Serving tasks: the bound rises from `players` to `players + joins_in_flight`, which is 8 to 16 with the default
  content. Each admitted connection costs heap outside the block:
  - quinn's connection state, up to `send_bytes` 256 KiB, `receive_bytes` 64 KiB, datagram buffers 64 + 1 KiB, and
    the stream windows;
  - the rustls handshake state;
  - the spawned `serve_session` task;
  - `Session`'s `frame` and `outgoing` buffers (`core/src/net/server.rs:205-222`);
  - and the transport's `incoming_buffer_size_total`, which becomes `connections() × receive_bytes`.

  In the worst case that is about 8 × ~390 KiB more at the default content. It stays the named exception of
  D-NQZOY45L24TQMRQ7, bounded from content. `block.rs:84-118` is the evidence that no pool inside the block follows
  the connection count. `network_peak_bytes` is a one-connection regression check and is unchanged.
- Memory block sizes: none change. The `CAPACITIES` test and `every_capacity_changes_the_declared_bytes...` must pass
  unchanged. A diff to `Block::bytes` or `Shared::bytes` is a design error, not a fix.
- The clients' "full" messages: the player's text is unchanged, since both paths are `Decline::ServerFull`
  (`content/local/en.ts:12`). What usually changes is the detail, which now names the seats more often than the
  refusal. The harness's C-client run (above) asserts the old texts and counts and must change with them.
  `client/src/visit_log_test.c:68` is a fixture of the seats text and stays.
- Bandwidth: a stranger at a full server may now fetch the whole content payload before it is declined, because the
  announcement does not say the server is full. This is bounded, but it is a new cost. It is a backlog candidate,
  not this unit's work.
- The takeover's wait: the returning join waits at its gate while the dead session is closed (`until_superseded`,
  `server/src/session.rs:244-253`), within `join_patience_ms`. A local close fails the session's awaits at once even
  on a dark link. The scenario's `sessions_replaced` assertion proves it on a truly dead link for the first time.
