---
status: proposed
date: 2026-12-10
read_if:
  - you change the server's join, its deadlines or capacity.joins_in_flight
refs:
  - server/src/session.rs#serve_session
  - core/src/net/server.rs#DECLINE_PATIENCE
  - core/src/content/server.rs#MAX_CONTENT_PATIENCE_MS
---

# D-KYR4DJWGXA6T6D4N One patience bounds a connection's whole join

## Context
The server takes a joins-in-flight permit when a connection arrives, before establishment and the hello. Neither had a deadline of the app's, and the listener's idle timeout ends only a silent transport, so a peer that kept its connection alive and never opened its control stream, never said hello, or took no bytes of the announcement held a place for ever; enough of them shut every join out.

## Decision
`content_patience_ms` runs from the connection's arrival through establishment, the hello and the announcement's send. The content stage keeps its own patience from the announcement, the payload's send within it. A decline's send is bounded by its own short patience and, at the hello, by the join's, whichever ends first.

## Why
A hello is one round trip, so a separate hello patience would be a knob nobody sets apart from the content's. Taking the permit after the hello instead would leave a phase before the gate holding a connection with no limit. Proposed until the owner answers hello-patience on drive-calls/2026-12-10-spawn-fetch.

## Consequences
- A stalled connection holds its place for at most two patiences, each within the content's bound, and no new setting exists.
- The welcome's send after admission is not yet bounded (a backlog item).
