# Design

## Problem
A full server keeps `capacity.joins_in_flight` connection places past its seats (D-YQ7DUUPOZY6J7B5R), so that a
player whose link died can reach the takeover (D-PGXHPDFUMPM7NPDX). The server's join
(`server/src/session.rs#join`, `:85-137`) runs in this order: the hello, the protocol check, the announcement, the
content stage, and only then the seat check (`seat_asked`). A stranger who arrives while every seat is taken is
therefore announced, and fetches the whole shared payload if its cache lacks the content (`content_stage`, `:144-178`).
It is told "every seat is taken" only after that. The cost is bounded but needless, and the stranger waits through a
fetch it can never use.

## When the server can tell "full"
- **At accept** (`server/src/server.rs#accept_sessions`), before TLS: nobody is known yet. A refusal here conveys
  nothing (D-YQ7DUUPOZY6J7B5R) and is already the bound past the connection places. A stranger cannot be told from a
  returning player at this point, which is why the spare places exist.
- **At `Pending::establish`** (`core/src/net/server.rs:74-80`): the client has proved its key in the TLS handshake,
  so `session.player()` is the joiner's fingerprint. This is the earliest point at which the server knows who joins.
- **The returning player.** A dead link's session holds its seat until the sim supersedes it (`Sim::admit`,
  `server/src/sim.rs:986-990`). Until then its network task has neither ended nor let go of its lane
  (`Lane::leave`), so a returning player is the player some seat's session is still attached to. The server can tell
  a stranger by identity, matching the joiner's fingerprint against the players whose sessions hold the seats. The
  network side already keeps that state: `Lane::attach` and `Lane::leave` (`server/src/lane.rs:308-318`), under the
  lane's `ticker` mutex.
- **What is certain before the sim decides.** If every seat has an attached session that is another player's, the
  seat check would decline `Full::Seats`. The only other way it could go is a seat freeing in between, which is the
  ordinary race of any "full". If any seat has no attached session (vacant, left, or admitted and not yet attached),
  or one seat's session is the joiner's, the join goes on as today. The verdict is therefore conservative: it may let
  through a join that the seat check then declines (two joins racing for the last seat), and it never says full where
  the seat check would seat, take over, or put the join back to wait for a leaving seat (D-76SZGSFVJWX72H5A).

The verdict runs after the protocol check and before the announcement. A peer of another protocol still learns that
first (D-HH3NYQT5LVTDT3SP), and nobody who is told full has been announced to.

## The wire
No new message, reason or field. `Declined { reason: ServerFull, detail }` answers the `Hello` in place of `Announce`,
as `Declined { ProtocolDigest }` already does. Both clients handle that: core's `handshake_and_fetch`
(`core/src/net/client.rs:463-468`) takes any `Declined` there, and the C client's `declined` (`client/src/visit.c:112-
117`) already allows for a server that "declined at the hello announced nothing". The layout `ALPN` pins (`Hello`,
`Declined`, the start of `Announce`) does not move, so the ALPN stays `mork/handshake3`.

The meaning does change: a server may now answer a speaker of its own protocol with `Declined` at the hello. The
session's meaning is written in protocol.rs's module doc, so that a change to the session moves the digest
(protocol.rs:66-73). Two places in that doc change:
- the join's run (`:10-11`): "`Hello`, `Announce` (or `Declined`: for another protocol, or by a server whose every
  seat another player holds) ...";
- `:15-16`: "a server with no place left answers the `Join` with `Declined`" becomes "answers the `Hello`, or the
  `Join`, with `Declined`".

Every byte of protocol.rs feeds `PROTOCOL_DIGEST` (`:74`), so the digest moves. Old clients would handle the decline,
so this is not needed for compatibility: the digest moves because the session's meaning changed, and that is what it
names. No pin re-pins, since no layout changed.

## What the client shows
Nothing new. The player sees the decline text the client's content gives for `server_full` ("the server is full",
`content/local/en.ts:12`) and the detail "every seat is taken: capacity.players is N", word for word what the seat
check says today. The view's announcement stays empty, because each join clears it (`client.rs:366`). The C client's
visit log therefore has no "server: build …" line for this decline, as for a protocol decline. The join is answered
sooner: there is no `AwaitingContent` and no fetch. No client code or content changes.

## Approach
1. **Each lane names its session's player.** The seat's own session records it, on the network side, with the
   ticker it already keeps:
   - Built: the lane's `holder: Mutex<Option<Fingerprint>>` sits beside `ticker`, a mutex of its own, because a
     `Ticker` cannot be made without a connection and the holder's module test builds none.
   - `attach(ticker, player)` (`:308-311`, called at `session.rs:61` with `session.player()`) records both. `leave`
     (`:315-318`) clears both.
   - Network side, `Lane::held_by_another(player) -> bool` locks and is true only for `Some(p)` with `p != player`.
   - Between `gate.admit` and `attach` (`session.rs:59-61`), the seat reads as not held, which only lets a join
     through.
   - No atomics, ordering or sim change. The cost is one uncontended lock per seat per join, at most `MAX_PLAYERS`.
   - `Lane::bytes` grows by the fingerprint (`size_of::<Self>()`). The block is still sized from `players` and frozen,
     so the `CAPACITIES` test and `every_capacity_changes_the_declared_bytes…` hold. The cornerstone
     D-PSG42SGCEEZ762OS is kept.
2. **The verdict and one detail.**
   - Built: `lane::every_seat_held_by_another(lanes, player) -> bool`, which is
     `lanes.iter().all(|lane| lane.held_by_another(player))`, in lane.rs beside the holder it reads.
   - In `join`, between the protocol check and the announcement (`session.rs:97-100`): when the verdict holds, return
     `decline(session, shared, Decline::ServerFull, full_detail(Full::Seats, capacity), Some(hello_by))`. The decline
     is bounded by the join's patience, as the protocol decline is.
   - `full_detail(Full, &ServerCapacityContent) -> MorkDeclineDetail` replaces the match at `:113-135` for the four
     `Full` cases. The seat check and the hello then say "full" in one place. The `None` (no seat within
     `join_patience_ms`) arm stays where it is.
   - The decline is logged by `log_decline` as today, and counts as a session started and declined `ServerFull`. Its
     connection place and its join in flight are freed before the close, as for every decline.
3. **Docs that state where a full server declines:**
   - protocol.rs's module doc, both places (above).
   - `SessionEnd::Declined` (`core/src/net/server.rs:91-93`): "by the server at the hello, for another protocol or a
     full server's seats, or at the join …".
   - `join`'s doc (`session.rs:81-84`).
   - The comment in core's `welcome` (`client.rs:604`) and the hello arm (`:463`).
   - The harness's scenario-7 comment (`tools/harness/src/run/client_test.rs:393-395`): "declined at its hello".
4. **Tests**, below. The failing ones are written first and seen to fail on main.
5. **Check and suite:** `mise run check`, analysis, `timeout 10m mise run test`, then CI (linux, windows,
   windows-run, which runs the C client's full-server run).

## Tests
Module tests (AGENTS.md, Adding a test 1), with no server:
- `lane.rs`: `a_seat_is_held_by_another_player_only_from_attach_until_leave`. With the holder set as `attach` sets
  it (a `Ticker` needs a connection, which a module test has none of), `held_by_another(q)` is true and
  `held_by_another(p)` is false. After `leave()`, both are false.
- The verdict over a few lanes (`Lane::new` on `test_options` capacities), also in lane.rs:
  `every_seat_held_by_another_is_full_and_one_held_by_the_joiner_or_left_or_vacant_is_not`. This is also the proof
  for a seat that is leaving: left but not yet vacant.

Scenarios. Each reworks an existing test and starts no new server:
- **`scenarios::handshake::a_full_server_takes_back_a_player_whose_link_died_declines_a_stranger_at_the_seat_and_gives_a_freed_seat_again`**
  (`server/tests/scenarios/handshake.rs:66-119`) is renamed
  `a_full_server_takes_back_a_player_whose_link_died_declines_a_stranger_at_its_hello_and_gives_a_freed_seat_again`.
  Its phases:
  1. Unchanged. `first` enters, and the dark peer (`join_and_vanish`) takes the second seat.
  2. The takeover, unchanged. It is now also the guard that the early verdict lets the returning player through: the
     returning player's key is the dark seat's holder.
  3. The stranger at its hello, the fail-first phase. Wait for `free_connection_places() == 1`, then
     `join(&mut stranger)`, which is `Declined`, `ServerFull`, with the detail "every seat is taken: capacity.players
     is 2" and `stranger.view().announcement == MorkAnnouncement::default()`: it was never announced to, so it had no
     content stage. Check `server_log_line` with the stranger's key, "declined by the server for server_full" and
     the detail. On main the stranger is announced, so the announcement assert fails.
  4. The refusal past the places. A stranger can no longer hold a place, so `connect_silently` (`test_peers.rs:165`)
     holds the last place and the join in flight. `refused` is then refused by the transport ("the server refused a
     new connection", and the server's "connection refused" line naming both capacities). The silent peer then leaves
     through an explicit `Silent::leave(self)`, a close with `CloseCode::Done` and `wait_idle`, as
     `AtContentStage::leave` does (`test_peers.rs:136-139`). Dropping it would rely on quinn's implicit close
     (L-DWIWCXT426VUQH5J), and if that close were lost, the place would only free after `content_patience_ms`. Then
     wait for `free_connection_places() == 1`. Assert `stats.declined() == 1` and `stats.connections.len() == 2`.
  5. A join straight after an orderly leave at a full server. `first` disconnects and the client is `Closed`. Then,
     with no wait for the seat to be freed, `refused` joins and is `Connected`. The client reports `Closed` only after
     the server has closed the connection (D-76SZGSFVJWX72H5A), and the server's `lane.leave()` (`session.rs:66`) runs
     before `session.end` (`:75`). So the verdict sees `first`'s seat either left (leaving in the sim, where the sim
     puts the join back until it is free) or already vacant, and lets the join through either way. This phase proves
     "admitted after an orderly leave", whichever of the two it meets. The leaving case on its own is proven by the
     verdict's module test. Today's `wait_for((1, 2))` is dropped: a spare place is free, and `first`'s place is freed
     before the close anyway.
  - `servers.txt`: the line moves to the new name and keeps its reason, with "a stranger's decline at the hello" for
    "a stranger's decline at the seat".
- **`scenarios::cache::a_fetching_client_holds_a_connection_but_no_seat`** (`server/tests/scenarios/cache.rs:401-418`,
  a server of `OTHER` content, so a joining client must fetch). It gets a tail phase: after `fetching` is declined
  and `sent == 3`, a `late` client joins while both seats are held. It is `Declined`, `ServerFull`, with the seats
  detail and an empty announcement, and `sent` stays 3: a stranger at a full server fetches nothing. This is the
  bandwidth criterion's proof, and it fails on main, where `sent` becomes 4. The test is renamed
  `a_fetching_client_holds_a_connection_but_no_seat_and_a_stranger_at_a_full_server_fetches_nothing`, and its
  `servers.txt` line moves under "since 2026-12-10" with a reason. Suggested reason: a server of other content than
  the install's, so that a client fetches, at two seats, where a fetch that outlived the last seat and a stranger who
  fetches nothing each need every seat taken. The unit review judges it.
- **The C client's full-server run** (`tools/harness/src/run/client_test.rs`, scenarios 7 and 11). The texts and
  counts do not change (`Sessions { started: 2, declined: 1, lost: 1 }`, the same detail and the same server line).
  Add one assert: the unseated client's log has no "server: build" line, so it was declined before any announcement.
  This fails on main, where the unseated client reached its content stage and logged the server.

No wall-time assertion is added. The suite gains no server. The cache scenario gains one join that is answered at its
hello, and the C-client run's unseated client is answered sooner. No step gets longer, so no `suite-measure` is owed
(Adding a test 5). The CI test-times step shows the change.

## Draft decision (written on main by the lead at finalize)
`record decision "Connection places are the seats and the joins in flight; a full server declines a stranger at its
hello" --importance structural --supersedes D-YQ7DUUPOZY6J7B5R`, with D-YQ7DUUPOZY6J7B5R's `read_if` lines and refs.
The handshake ref takes the scenario's new name, and `server/src/lane.rs#Lane` and `server/src/session.rs#join` are
added. The text is D-YQ7DUUPOZY6J7B5R's, with these changes:
- Decision: "A connection past the seats is declined as full at the seat check, which names the seats" becomes "A
  connection past the seats is declined as full, naming the seats, in answer to its hello when every seat is held by
  another player's session that has not left, else at the seat check. Each seat's session records its player on the
  seat's lane from attach until leave. The verdict only ever errs toward going on, and the seat check stays the
  authority."
- Why, added: the key is proven in the TLS handshake, and a dead link's session holds its seat until it is taken
  over, so the hello is the earliest point at which a returning player can be told from a stranger. It is after the
  protocol check, so skew is still told first. No message or layout changes, because a `Declined` already answers a
  hello.
- Consequences: "A stranger at a full server is handshaken, announced and may fetch the content before the seat check
  declines it" becomes "A stranger at a full server costs a TLS handshake and a hello, and holds its place only for
  them, never for the content. A join that races another for the last vacant seat may still fetch and be declined at
  the seat check. A newcomer at a full character table (`Full::Characters`, D-U5OHKI2VEOLJ6MUD) still fetches before
  it is declined: only the sim can judge the table, the condition needs every character kept or played, and its cost
  is bounded as before (owner default, reviewed). A worldgen-skewed client at a full server is told 'full' first and
  learns of the skew on a later join that finds a seat." The rest stays.

## Alternatives considered
- **Ask the sim through a gate before the announcement**, as a dry run of `admit`: one rule, and it could tell
  `Full::Characters` too. It loses because the probe holds one of the `pending_joins` gates and waits up to a tick, so
  it competes with real joins for gates, and it adds gate states and a dry-run path through `admit` for a saving.
- **The sim publishes each seat's holder in atomics** (the first draft): it needs the gate's player words moved into a
  shared type, a sim-side write at admit, a fixed order of stores in `forget_leaving`, and an argument about torn
  reads. The session's own `attach` and `leave` already mark the same span under a mutex (design review 1).
- **`stats.seats_taken == players`**: it counts a leaving seat as taken, so it would say full to a rejoin straight
  after an orderly leave (breaking D-76SZGSFVJWX72H5A). It also cannot tell a takeover from a stranger.
- **Announce, then decline before the content stage**: the client would have to expect a `Declined` after `Announce`
  where it now asks for content (`fetch`, `client.rs:502-503`) or waits for its own `Join`, which is a client change
  in core and a new place for a decline. The announcement would tell a stranger nothing it can use. Its one gain, a
  worldgen-skewed client learning of the skew first, is owner question 1.
- **A "full" flag in `Announce`**: this changes the layout and every reader of the announcement, the client must act
  on it, and the stranger is still announced to.
- **Refuse in the TLS verifier**: this gives a connect failure with no reason, which D-HH3NYQT5LVTDT3SP rules out.

## Risks & open questions
Owner items. These are decided defaults, agreed by design review 1. They do not block the work, and the owner may
overturn any of them:
1. **A worldgen-skewed client at a full server is told "full" first.** The client judges the worldgen from the
   announcement, which a stranger at a full server no longer gets, so it learns of the skew on a later join that finds
   a seat. Both reasons are true, and "full" is the one the server knows. A peer of another protocol is still told
   that first. The alternative was to announce and then decline, at the cost of a client change (Alternatives).
2. **The early verdict covers seats only.** These are the case D-YQ7DUUPOZY6J7B5R created, and the only case that can
   be judged off the sim thread. A new player at a table of kept characters still fetches and is then declined
   (`Full::Characters`). That is rare: every character must be kept or played (D-U5OHKI2VEOLJ6MUD), and the cost is
   bounded. No backlog item is filed. This is noted in the decision's consequences instead.
3. **The server-full log line does not name the stage.** It is one line, the same at the hello and at the seat check,
   because the reason, the detail and the operator's fix (raise `capacity.players`) are the same. The content-sent
   count already shows the bandwidth.

Risks:
- **A false "full" would lock a returning player or a rejoin out.** This is guarded by construction:
  - A seat counts as held only while its session is attached, from `attach` to `leave`, under the lane's mutex.
  - A seat whose session is the joiner's means "go on".
  - A dead link's session is still attached, so its player's return goes on to the takeover.
  - A rejoin after an orderly leave meets a seat that is left or vacant: the client reports `Closed` only after the
    server's close, which follows `lane.leave()`.

  Scenario phases 2 and 5 prove the takeover and the rejoin at a full server.
- **A seat that frees just after the verdict.** The stranger is told "full" an instant before a seat frees. This is
  the same race as any "full" answer, and the player tries again. The reverse case, a vacant seat taken by a join
  ahead, leaves today's bounded cost in place.
- **The protocol digest moves.** Every peer must come from the same commit, as already for the demo servers and the
  owner's client (AGENTS.md, demo). A peer of the old build is declined as `ProtocolDigest`.
- **The record's ref.** Renaming the handshake scenario breaks D-YQ7DUUPOZY6J7B5R's ref to it, so `dp check` on the
  branch flags it until the lead's supersede lands with the merge, in the same merge commit. The rename is kept
  because the old name would state something false.
- **The block grows by about 40 bytes per seat.** The holder is a fixed field of a lane, and `players` sizes the
  lanes. The block's declared bytes include it through `size_of::<Lane>()`. If a test pins an exact byte count, it is
  re-pinned in the same commit, with the reason given. `every_capacity_changes_the_declared_bytes…` still holds.
