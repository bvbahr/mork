---
date: 2026-12-26
read_if:
  - you make server or client tests cheaper
refs:
  - server/src/sim.rs#Arena
  - capi/src/state.rs#start_with_actors
---

# L-3ERNW6A7SOP4AKQP A small server test spends its time on the block and the floor, not on the content

## Observation
A small server test does not spend its time where it seems to. Loading the compiled content costs it under half a millisecond, though every test has a process of its own and loads it again; making the server's block and laying the floor voxel by voxel cost about 48 ms, nearly the whole of it. A client test of the state spent nine tenths of its load in deriving the coarse meshes of actors that most such tests never draw. Sizing the test's world to the test, laying the floor as chunks, and loading actors only where a test needs one took 16 s of 84 off the Rust step on the measuring host, together with cheaper mesh and navigation tests.

## Why it matters
Sharing the loaded content between tests, or putting tests together in one process for its sake, wins nothing. A test that opens a server with the game's own capacities pays for them on every run, and so does a client test that loads actors.
