---
status: accepted
date: 2026-12-10
read_if:
  - you test the client's clock or add a test-only way to lose a message kind
refs:
  - core/src/shared.rs#ignore_ticks
  - capi/src/state.rs#ignore_ticks
  - server/tests/night.rs
---

# D-IBRULKICUTKAUGUH A test loses Ticks alone through a test-only switch on the core's shared state

## Context
Night task 1's client keeps the game's time between the server's Ticks; a test must show the clock holding when Ticks alone are lost, with every other datagram still arriving. No shipped path drops a chosen message kind.

## Decision
A test drops Ticks alone through a switch on the core's shared state, compiled only under the core's `test-peers` feature; the C API reaches it under `test-inputs`, which enables `mork-core/test-peers`. No shipped build has either.

## Why
Losing Ticks at the socket would lose everything else too, and a proxy that parses datagrams would be a second codec. A switch where Ticks are received loses exactly them, and a feature gate keeps it out of every shipped binary, as the other test-only peers are.

## Consequences
Another message kind lost alone gets its own switch beside it, under the same feature, rather than a general filter nobody needs yet.
