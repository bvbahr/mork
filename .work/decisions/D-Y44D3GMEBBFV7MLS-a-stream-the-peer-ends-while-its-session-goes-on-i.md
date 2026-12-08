---
status: accepted
date: 2026-12-07
read_if:
  - you add a QUIC stream to the protocol, or change how a session reads one
refs:
  - core/src/net/server.rs#Inputs
  - server/src/session.rs#carry_inputs
---

# D-Y44D3GMEBBFV7MLS A stream the peer ends while its session goes on is a breach

## Context
Inputs moved to a stream of their own; a peer could finish or reset either stream while keeping the connection.

## Decision
Finishing or resetting any stream while the session goes on ends the session as a breach, whichever stream; the input stream takes only inputs, held in one place, and a message of another kind is refused at its tag before its body is read.

## Why
A half-closed session has no defined meaning, and refusing at the first byte keeps a hostile client from making the server read an oversized message.

## Consequences
Every new stream comes with this rule; the hostile scenarios cover both streams.
