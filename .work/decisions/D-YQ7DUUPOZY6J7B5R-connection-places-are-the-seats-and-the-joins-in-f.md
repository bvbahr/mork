---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you change connection admission, player capacity or the join gate
  - you interpret the server's network heap measurements or change transport limits
  - you change what a full server tells a joining player
refs:
  - server/src/server.rs#accept_sessions
  - server/src/server.rs#Active
  - server/src/block.rs#Shared
  - core/src/content/server.rs#ServerCapacityContent
  - server/src/session.rs#serve_session
  - core/src/net/tls.rs#server_config
  - server/tests/scenarios/handshake.rs#a_full_server_takes_back_a_player_whose_link_died_declines_a_stranger_at_its_hello_and_gives_a_freed_seat_again
  - server/tests/allocation.rs#a_session_ended_while_an_answer_waits_to_be_sent_leaves_the_answer_buffer_to_the_next
  - test-support/src/lib.rs#group_peak_bytes
supersedes:
  - D-LXIQ4QTCORFCS2HI
---

# D-YQ7DUUPOZY6J7B5R Connection places are the seats and the joins in flight; the network peak is a regression check

## Context
A connection consumes transport resources before it earns a seat and can retain them after giving the seat back. The join gate alone cannot bound that population. Quinn's public settings constrain transport credit but not every allocation outside the server block (D-NQZOY45L24TQMRQ7). A session whose link dies without a goodbye keeps its connection place until `idle_timeout_ms`; with places equal to the seats, the same player's reconnect at a full server was refused before the handshake that would say who they are, so the takeover D-PGXHPDFUMPM7NPDX promises was never reached. This supersedes D-LXIQ4QTCORFCS2HI, which bounded serving tasks by `capacity.players`.

## Decision
Connection places, `capacity.players + capacity.joins_in_flight`, bound the active serving tasks. A task holds its place from before the handshake until just before its session closes the connection (D-76SZGSFVJWX72H5A), independent of the join gate and the seats. A refusal before authentication conveys neither identity nor seat detail. A connection past the seats is declined as full at the seat check, which names the seats. The transport's waiting attempts are bounded by the same count. The network-worker high water is a regression check, not a quota.

## Why
Seated sessions are at most `players`, so with no join in flight a returning player always finds a place and reaches the takeover (D-PGXHPDFUMPM7NPDX). A player whose link died is not locked out until `idle_timeout_ms`. The spare places are sized by `joins_in_flight` and not by a new setting, because every connection beyond the seats is a joining one and that capacity already prices them (owner, 2026-12-15, spare places over a reserve). The listener still refuses before the handshake, so excess attempts cost no TLS. Waiting for authentication or seat admission before taking a place would leave earlier work outside the limit, and a peak catches transient growth that a final live reading misses.

## Consequences
A stranger at a full server is handshaken, announced and may fetch the content before the seat check declines it. That costs at most `joins_in_flight` at a time, each within the D-KYR4DJWGXA6T6D4N patience, and it counts as a session started and declined. Joining connections can still take the spare places. A returning player who arrives while they are all taken is refused until one frees, within that patience. No pool in the server block follows the connection count. The per-connection heap outside it now scales with `players + joins_in_flight`. That heap is the named exception of D-NQZOY45L24TQMRQ7, bounded from content: quinn's state within the send, receive and datagram windows, the TLS handshake, the serving task, `Session`'s buffers, and the transport's incoming buffers, `connections() × receive_bytes` in total. Draining after close stays outside the count, and the worker-group measurement still cannot cap third-party allocation (B-HFQL4VYHNZAJF3MU).
