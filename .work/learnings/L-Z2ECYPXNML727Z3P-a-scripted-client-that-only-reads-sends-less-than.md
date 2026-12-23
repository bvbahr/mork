---
date: 2026-12-23
read_if:
  - you measure what a player's connection sends, or name the busiest player of a test
refs:
  - server/tests/support/world.rs
---

# L-Z2ECYPXNML727Z3P A scripted client that only reads sends less than a player does

## Observation
A test client that only takes what it is sent uplinks its acknowledgements and little else, while a player sends an input every tick. The order of the seats is not the order of the connections either, so a rate read by position names the wrong player.

## Why it matters
An uplink budget held on such clients passes whatever play costs. Judge clients that send inputs, raise a rate to one input a tick where a client fell behind, and match a connection to its seat by identity.
