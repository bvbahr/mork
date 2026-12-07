---
status: accepted
date: 2026-12-04
read_if:
  - you change Cargo profiles
  - a test bounds a time that the core's speed decides
refs:
  - Cargo.toml
  - server/tests/scenarios/terrain.rs
---

# D-UMDLUXUBCEDIXSMV mork-core builds optimised in every profile

## Context
Unoptimised meshing in a dev build starved the server's tick thread in the world tests, which run three clients with two meshing workers each beside a server whose tick budget they assert; the remesh bound failed too.

## Decision
The core is built at opt-level 2 in dev builds as in release.

## Why
The tests measure the game's timing, and a debug core's timing is not the game's; the core's own code is what tests and runs, while debug checks stay on in the rest.

## Consequences
A test bound that holds only because of this is coupled to the profile; that coupling is backlog.
