---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you change connection admission, player capacity or the join gate
  - you interpret the server's network heap measurements or change transport limits
  - you change what a full server tells a joining player
  - you change where or when the server declines a join as full
refs:
  - server/src/server.rs#accept_sessions
  - server/src/server.rs#Active
  - server/src/block.rs#Shared
  - core/src/content/server.rs#ServerCapacityContent
  - server/src/session.rs#serve_session
  - server/src/session.rs#join
  - server/src/lane.rs#Lane
  - server/src/lane.rs#every_seat_held_by_another
  - core/src/net/tls.rs#server_config
  - server/tests/scenarios/handshake.rs#a_full_server_takes_back_a_player_whose_link_died_declines_a_stranger_at_its_hello_and_gives_a_freed_seat_again
  - server/tests/scenarios/cache.rs#a_fetching_client_holds_a_connection_but_no_seat_and_a_stranger_at_a_full_server_fetches_nothing
  - server/tests/allocation.rs#a_session_ended_while_an_answer_waits_to_be_sent_leaves_the_answer_buffer_to_the_next
  - test-support/src/lib.rs#group_peak_bytes
supersedes:
  - D-YQ7DUUPOZY6J7B5R
---

# D-QOXN5NQH26F6AGBU Connection places are the seats and the joins in flight; a full server declines a stranger at its hello

## Context
A connection consumes transport resources before it earns a seat and can retain them after giving the seat back. The join gate alone cannot bound that population. Quinn's public settings constrain transport credit but not every allocation outside the server block (D-NQZOY45L24TQMRQ7). A session whose link dies without a goodbye keeps its connection place until `idle_timeout_ms`; with places equal to the seats, the same player's reconnect at a full server was refused before the handshake that would say who they are, so the takeover D-PGXHPDFUMPM7NPDX promises was never reached. The spare places that fix this (D-YQ7DUUPOZY6J7B5R, superseded here) let a stranger at a full server be handshaken, announced and fetch the whole shared payload before the seat check declined it. This supersedes D-YQ7DUUPOZY6J7B5R, which declined such a stranger only at the seat check.

## Decision
Connection places, `capacity.players + capacity.joins_in_flight`, bound the active serving tasks. A task holds its place from before the handshake until just before its session closes the connection (D-76SZGSFVJWX72H5A), independent of the join gate and the seats. A refusal before authentication conveys neither identity nor seat detail. A connection past the seats is declined as full, naming the seats, in answer to its hello when every seat is held by another player's session that has not left, else at the seat check. Each seat's session records its player on the seat's lane from attach until leave. The verdict only ever errs toward going on, and the seat check stays the authority. The transport's waiting attempts are bounded by the same count. The network-worker high water is a regression check, not a quota.

## Why
Seated sessions are at most `players`, so with no join in flight a returning player always finds a place and reaches the takeover (D-PGXHPDFUMPM7NPDX). A player whose link died is not locked out until `idle_timeout_ms`. The spare places are sized by `joins_in_flight` and not by a new setting, because every connection beyond the seats is a joining one and that capacity already prices them (owner, 2026-12-15, spare places over a reserve). The listener still refuses before the handshake, so excess attempts cost no TLS. Waiting for authentication or seat admission before taking a place would leave earlier work outside the limit, and a peak catches transient growth that a final live reading misses.

The key is proven in the TLS handshake, and a dead link's session holds its seat until it is taken over, so the hello is the earliest point at which a returning player can be told from a stranger. The verdict comes after the protocol check, so skew is still told first (D-HH3NYQT5LVTDT3SP). No message or layout changes, because a `Declined` already answers a hello; the protocol digest moves because the session's meaning changed (D-4Y4EBIKXBMFBDA77). The seat's own session marks the span under the lane's mutex, so the sim publishes nothing and the holder is a fixed field of each lane, sized by `players` (D-PSG42SGCEEZ762OS). Counting taken seats instead would say full to a rejoin straight after an orderly leave (D-76SZGSFVJWX72H5A) and could not tell a takeover from a stranger.

## Consequences
A stranger at a full server costs a TLS handshake and a hello, and holds its place only for them, never for the content. A join that races another for the last vacant seat may still fetch and be declined at the seat check. A newcomer at a full character table (`Full::Characters`, D-U5OHKI2VEOLJ6MUD) still fetches before it is declined: only the sim can judge the table, the condition needs every character kept or played, and its cost is bounded as before (owner default, reviewed). A worldgen-skewed client at a full server is told "full" first and learns of the skew on a later join that finds a seat. Every decline counts as a session started and declined, within the D-KYR4DJWGXA6T6D4N patience. Joining connections can still take the spare places. A returning player who arrives while they are all taken is refused until one frees, within that patience. No pool in the server block follows the connection count. The per-connection heap outside it now scales with `players + joins_in_flight`. That heap is the named exception of D-NQZOY45L24TQMRQ7, bounded from content: quinn's state within the send, receive and datagram windows, the TLS handshake, the serving task, `Session`'s buffers, and the transport's incoming buffers, `connections() × receive_bytes` in total. Draining after close stays outside the count, and the worker-group measurement still cannot cap third-party allocation (B-HFQL4VYHNZAJF3MU, not pursued).
