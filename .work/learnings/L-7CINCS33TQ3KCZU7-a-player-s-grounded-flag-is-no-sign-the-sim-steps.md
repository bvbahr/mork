---
date: 2026-12-10
read_if:
  - a test or client waits for a new player to be ready to move
refs:
  - core/src/movement.rs#stand
  - server/tests/allocation.rs
---

# L-7CINCS33TQ3KCZU7 A player's grounded flag is no sign the sim steps it

## Observation
A new player is grounded from its first word, yet the sim does not step it until the chunks around it are held, so a test that waited for grounded raced the residency and measured a stalled player; on CI this showed as a heap that grew in every span.

## Why it matters
A wait for a player that can move waits for an input the server has applied (applied_seq) or for residency to settle, never for grounded.
