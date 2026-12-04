---
status: accepted
date: 2026-12-04
read_if:
  - you add a limit to what a client may ask the server for
refs:
  - server/src/world.rs
---

# D-6QHJOSKYWLWC7E27 A server refuses a want it will not serve with a reason the client sees, and keeps the client

## Context
The first world server treated a want past its subscription cap as a protocol violation and dropped the connection, and its cap counted every client together.

## Decision
Limits on what a client may ask for are per client. A want past a limit, or outside the world, is answered with a Refused that names the chunk and the reason, and the connection stays.

## Why
Reaching a limit is a normal consequence of a player's settings, not misbehaviour, and a shared cap let one client lock others out; a visible refusal tells the client what to shrink, where a disconnect tells it nothing.

## Consequences
Disconnects stay for malformed or hostile traffic only.
