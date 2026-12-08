---
status: accepted
date: 2026-12-04
read_if:
  - you add a long action, sleeping, crafting, reading or a time-based rate
  - you touch clocks or day/night
  - you decide what happens to a world while no server runs
  - you write the save
refs:
  - server/src/sim.rs
supersedes:
  - D-SHEK7V45XSFBH4T5
---

# D-ACRGUUGY43XFEXGW Game time runs exactly while a server runs, and never pauses or compresses

## Context
Deadvox pillar 1 compressed time while the player slept, crafted or read. In a shared world, one player's compression is everyone's. Single-player runs a server as a child of the client (D-B55FU43Y54ZJ5EEM), so it must also be said what time does when nobody runs a server.

## Decision
Game time runs at a constant GameTimeFactor times wall-clock time, exactly while a server runs. There is no pause and no compression. A long action takes short wall time but long game time: reading a book might take 30 real seconds, which is GameTimeFactor × 30 game seconds.

A stopped server, single-player included, is a stopped world: only a running server has a running world. An empty but running server keeps running, and its abstract hordes keep moving across the region graph.

## Why
Per-player time bubbles are incoherent in a shared world, and "compress when everyone consents" makes one player's choice everyone's problem. A constant factor keeps the feeling of long actions with one rule that holds everywhere. Catching a closed world up on load would add a catch-up mechanism and its costs for little; freezing keeps one rule.

## Consequences
- Content rates are written in game time. Skelly's compression ramp and the clock it needed go away.
- Sleeping is a long action that skips nothing.
- GameTimeFactor is a value, not a mechanism.
- The save records the wall-clock time at shutdown, so a later catch-up remains possible without a format change.
