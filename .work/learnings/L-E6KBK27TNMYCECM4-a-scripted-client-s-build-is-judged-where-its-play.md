---
date: 2026-12-09
read_if:
  - you write a test or scenario whose scripted clients build
  - a build-counting test flakes
refs:
  - server/tests/allocation.rs#stand_still
  - server/src/sim.rs#step_player
---

# L-E6KBK27TNMYCECM4 A scripted client's build is judged where its player stands when the build applies, not where it aimed

## Observation
A moving player can build. The server judges a build from the player's position at the start of the tick that applies it, not where the client last heard it stand; if the player has moved since the scripted client aimed, the same look can be judged from a different place and denied (Unseen, or no aim while airborne). A player whose ground is not yet loaded has its builds dropped, and a player near a chunk's top aims from its eyes' chunk, which must be held too. steady_ticks flaked on all four.

## Why it matters
A test that counts builds, and is not about moving aim, waits for a still, grounded player, settled residency (`residency_settled`), a client current to the server's tick and the eyes' chunk held, as steady_ticks does; otherwise it also tests moving aim and fails on a slow host while the server is right. This is the test's control, not a rule on players.
