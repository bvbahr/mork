---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you change the server's join, its deadlines or capacity.joins_in_flight
refs:
  - server/src/session.rs#serve_session
  - core/src/net/server.rs#DECLINE_PATIENCE
  - core/src/content/server.rs#MAX_CONTENT_PATIENCE_MS
  - server/src/session.rs#seat_asked
  - server/src/server.rs#Active
  - server/src/server.rs#queued_connections_give_back_their_places_on_their_arrival_deadline
---

# D-KYR4DJWGXA6T6D4N The content patience bounds a join from the connection's arrival

## Context
Connection admission precedes the join gate, so waiting for a join place can consume time before establishment and the hello. Neither had a deadline of the app's, and the listener's idle timeout ends only a silent transport, so a peer that kept its connection alive and never opened its control stream, never said hello, or took no bytes of the announcement held a place for ever; enough of them shut every join out.

## Decision
The first content patience runs from the connection's arrival through any wait for the join gate, establishment, the hello and the announcement's send. The content stage keeps its own patience from the announcement, the payload's send within it. A decline's send is bounded by its own short patience and, at the hello, by the join's, whichever ends first.

## Why
A hello is one round trip, so a separate hello patience would be a knob nobody sets apart from the content's. Taking the permit after the hello instead would leave a phase before the gate holding a connection with no limit. The owner chose one setting (drive-calls/2026-12-10-spawn-fetch, hello-patience: one-setting): the join's patience covers a silent connection, and no new setting is added.

## Consequences
- A stalled connection holds a connection place from admission, and a join place only once the gate opens. Waiting for the gate consumes the first content patience rather than earning a fresh one. The content stage, the seat request and a decline keep their own bounds, so no further patience is needed (`core/src/content/server.rs#ServerCapacityContent`).
- The welcome's send after admission is not yet bounded (B-ZTT7WJAHJWZYXC5T); it holds no place among the joins in flight.
