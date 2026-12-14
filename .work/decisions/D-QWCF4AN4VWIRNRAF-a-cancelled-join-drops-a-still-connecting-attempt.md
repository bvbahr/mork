---
status: accepted
importance: structural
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
A cancelled join must not let an immediate reconnect take a second server place, and a player who gives up on a server that never answers must get control back at once. Dropping a still-connecting attempt with no RTT sample sets quinn's close-drain timer from the default initial RTT (about 3 s; L-6O73CHXF4XXRWPYQ), rather than waiting on a peer close acknowledgement or the idle timeout, so awaiting `wait_idle()` on its endpoint would stall the give-up for seconds.

## Decision
An established connection is closed and drained before the cancel is reported. An attempt still connecting is dropped without draining, and the probe retry window opens anyway, since its Initial may already hold a place on the server.

## Why
- Draining a still-connecting attempt with no RTT sample would block the give-up on a silent server for quinn's ~3 s initial-RTT close-drain timer (L-6O73CHXF4XXRWPYQ), rather than a close acknowledgement or the idle timeout.
- Dropping every attempt undrained would leave an established connection's place held on the server until it timed out.
- The retry window covers the place an undrained Initial may hold.

## Consequences
A reconnect to the same address within the retry window retries `CONNECTION_REFUSED` up to the window even when the dropped attempt never reached a genuinely full server; reconnects that are not refused, or go to another address, do not wait on the retry window.
