---
date: 2026-12-09
read_if:
  - you write a test or scenario whose scripted clients build
  - a build-counting test flakes
refs:
  - server/tests/allocation.rs#stand_still
  - server/src/sim.rs#step_player
---

# L-E6KBK27TNMYCECM4 A scripted client's build is judged where its player stands when the build applies

## Observation
The server judges a scripted client's build where its player stands when the build applies, not where the client last heard it stand. A walking player's builds are denied (Unseen, or no aim while airborne); a player whose ground is not yet loaded has its builds dropped; a player near a chunk's top aims from its eyes' chunk, which must be held too. steady_ticks flaked on all four.

## Why it matters
A test that counts builds builds from a player standing still and grounded, on ground the sim holds (`residency_settled`), from a client current to the server's tick, holding the chunk its eyes are in; otherwise it fails on a slow host while the server is right.
