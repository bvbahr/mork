---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you size a datagram message or a count carried in one
  - you change the transport, quinn or connection ids
refs:
  - core/src/protocol.rs#MAX_DATAGRAM_BYTES
  - core/src/net/server.rs#Ticker
---

# D-36K4AQOLEWBYYNCE The datagram ceiling is QUIC's floor for any path and connection id; every datagram count derives from it

## Context
The ceiling was copied from the largest digest message (962 B), so the counts carried in a datagram (actors, digests) followed a message rather than the transport, and a bigger actor record would have cut the actors per datagram below the "eight players and the mobs around them" assert.

## Decision
The ceiling is the smallest datagram every QUIC connection carries: the minimum path payload, less the short header at the longest connection id a client may choose and its tag, less the DATAGRAM frame's bound. Every per-datagram count derives from it, and a test on a real connection pins it to quinn exactly. It holds for a client that takes DATAGRAM frames that large, as mork's client does; one that takes less is dropped as gone on its first full datagram.

## Why
A floor that holds on every path needs no path MTU discovery to be right, so no datagram is ever cut or refused on a path that is merely small. Deriving the counts keeps one source; pinning the test to quinn turns a dependency's change in overhead into a failing test instead of dropped players.

## Consequences
Raising the counts this way may exceed the downlink budget, which is a placeholder until it is set from a target connection (B-2A7BOWBMRMBGMAOP). A quinn upgrade that changes the overhead fails the pinning test.
