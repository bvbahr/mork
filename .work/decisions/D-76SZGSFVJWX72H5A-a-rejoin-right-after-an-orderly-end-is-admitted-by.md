---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - you change how a session ends, a leave, or a decline
  - you change when a connection place or a seat is freed
refs:
  - server/src/session.rs#serve_session
  - core/src/net/client.rs#leave
  - core/src/net/client.rs#await_server_close
  - core/src/net/server.rs#Session::decline
  - server/src/sim.rs#Sim::admit
---

# D-76SZGSFVJWX72H5A A rejoin right after an orderly end is admitted by construction

## Context
A rejoin right after a leave or a decline could be refused as "server full". The client heard that the session had ended before the server had freed the session's connection place.

## Decision
A rejoin right after an orderly end, whether a leave or a decline by either side, is admitted by construction. The server frees the session's connection place before it closes the connection. The client reports the end only after the server has closed it. A join that arrives while a seat is still being freed waits at its gate instead of being declined.

## Why
- The player who joins last is the one at the keyboard (D-PGXHPDFUMPM7NPDX), so a player who comes straight back must not be turned away.
- A decline must name the true reason (D-WKXBE4UQWRSC7MZS), and the server was not full.
- Making tests wait for a place to free would only have hidden the fault from them; a real player who reconnects at once would still be told the server is full.

## Consequences
A leave and a decline each take one more round trip on the client, bounded by the goodbye timeout. Test servers must end their sessions on a goodbye or a decline, or every disconnect waits out that timeout.
