---
status: accepted
date: 2026-12-04
read_if:
  - you add a long action, sleeping, crafting, reading or a time-based rate
  - you touch clocks or day/night
refs:
---

# D-SHEK7V45XSFBH4T5 Game time never pauses or compresses

## Context
Deadvox pillar 1 compressed time while the player slept, crafted or read. In a shared world, one player's compression is everyone's.

## Decision
Game time always runs at a constant GameTimeFactor times wall-clock time. There is no pause and no compression. A long action takes short wall time but long game time: reading a book might take 30 real seconds, which is GameTimeFactor × 30 game seconds.

## Why
Per-player time bubbles are incoherent in a shared world, and "compress when everyone consents" makes one player's choice everyone's problem. A constant factor keeps the feeling of long actions with one rule that holds everywhere.

## Consequences
- Content rates are written in game time. Skelly's compression ramp and the clock it needed go away.
- Sleeping is a long action that skips nothing.
- GameTimeFactor is a value, not a mechanism.
