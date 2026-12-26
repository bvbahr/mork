---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you change where or when zombies come out of a horde
  - you change how far players are told of other actors
refs:
  - server/src/sim/herds/unfold.rs#step_herds
  - core/src/content/server.rs#ServerHerdsContent
---

# D-TIRTXQGYAHLUCKXA A zombie comes out of its horde only beyond every player's reach, so nothing has to prove it unseen

## Context
A zombie must never turn up in plain sight. The owner first allowed a spot nearer than the reach in which players are told of others, where it was hidden from them, and then chose the reach itself (sheet 2026-12-25, `come-out` = `beyond-96`), noting that 96 m is a value and not a law.

## Decision
A zombie is put down only strictly farther sideways than that reach from every player, on the tick it is put down. The distances of coming out and folding are given as what they add to the reach, never as distances of their own.

## Why
- No client is told of it where it appears, on any ground, by day or night, at any view distance and with any camera. Nothing has to be proven.
- The rejected way, hidden by ground or by looking elsewhere, needs thousands of reads for one body and one player and is no proof even then (an opening may lie between two lines of sight), and whoever looks elsewhere may turn at any moment.
- A server with another reach needs no second change, and the rule cannot fall behind it.

## Consequences
- Whoever is suddenly in the middle of a horde, by joining or by dying, finds only those near them that were live already.
- A zombie still turns up at the edge of what is told, as every actor there does. How that looks is the client's matter.
