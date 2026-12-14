---
status: accepted
date: 2026-12-14
read_if:
  - changing how join, welcome or Disconnect close a connection
  - a give-up or reconnect waits on a silent server
refs:
  - core/src/net/client.rs#CancelledJoin
  - capi/tests/c_api.rs#a_join_no_server_answers_can_be_given_up
---

# D-QWCF4AN4VWIRNRAF A cancelled join drops a still-connecting attempt without draining it

## Context
A cancelled join must not let an immediate reconnect take a second server place, and a player who gives up on a server that never answers must get control back at once. Draining an endpoint waits for the peer to acknowledge the close, and a silent server never does.

## Decision
An established connection is closed and drained before the cancel is reported. An attempt still connecting is dropped without draining, and the probe retry window opens anyway, since its Initial may already hold a place on the server.

## Why
- Draining every cancelled attempt would block the give-up on a silent server for the whole idle timeout.
- Dropping every attempt undrained would leave an established connection's place held on the server until it timed out.
- The retry window covers the place an undrained Initial may hold.

## Consequences
A reconnect right after a cancel waits out the retry window even when the dropped attempt never reached the server.
