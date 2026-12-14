---
status: accepted
date: 2026-12-10
read_if:
  - you test the client's clock or add a test-only way to lose a message kind
refs:
  - core/src/shared.rs#ignore_ticks
  - core/src/shared.rs#ignore_actors
  - core/src/shared.rs#actors_queued_tick
  - capi/src/state.rs#ignore_ticks
  - capi/src/state.rs#ignore_actors
  - capi/src/state.rs#actors_queued_tick
  - server/tests/night.rs
  - server/tests/scenarios/walk.rs#lose_each_stream_of_the_tick
---

# D-IBRULKICUTKAUGUH A test loses Ticks alone through a test-only switch on the core's shared state

## Context
Night task 1's client keeps the game's time between the server's Ticks; a test must show the clock holding when Ticks alone are lost, with every other datagram still arriving. No shipped path drops a chosen message kind.

## Decision
A test drops Ticks or Actors alone through switches on the core's shared state (`ignore_ticks`, `ignore_actors`, beside `actors_queued_tick` for pump-coalescing sync), compiled only under the core's `test-hooks` feature; the C API reaches them under `test-inputs`, which enables `mork-core/test-hooks`. No shipped build has either.

## Why
Losing Ticks at the socket would lose everything else too, and a proxy that parses datagrams would be a second codec. A switch where Ticks are received loses exactly them, and a feature gate keeps it out of every shipped binary, as the other test-only peers are.

## Consequences
Another message kind lost alone gets its own switch beside them (as `ignore_actors` did beside `ignore_ticks`), under the same feature, rather than a general filter nobody needs yet.
