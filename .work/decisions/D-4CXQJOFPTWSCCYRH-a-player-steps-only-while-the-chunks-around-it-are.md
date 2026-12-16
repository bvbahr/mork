---
status: accepted
importance: structural
date: 2026-12-05
read_if:
  - you change residency, the sim's reach or actor stepping
refs:
  - server/src/residency.rs#holds_around
  - core/src/content/habitus.rs#STEP_REACH_CHUNKS
  - server/src/sim.rs#step_mob
---

# D-4CXQJOFPTWSCCYRH An actor steps only while the chunks around it are resident

## Context
An actor must not move through ground the sim cannot see, and a chunk not yet resident reads as solid. Residency is held only around players; slice zombie widened the rule from players to every actor (owner, 2026-12-11).

## Decision
An actor steps only while its chunk and every neighbour within the step reach are resident. Otherwise its step is stalled: it does not step, and the stall is counted, a mob's apart from the players'. A mob without held ground freezes where it stands, neither despawned nor given residency of its own, until its neighbourhood is held again; movement outside player residency belongs to the horde's tiers.

## Why
Stepping against a missing chunk would trap or misplace a walker in ways that depend on load timing. Letting a mob step where residency does not hold would need generation on the tick, or steps against a world the sim lacks. Moving mobs beyond every player's reach is the horde's abstract tier, not residency's.

## Consequences
- The sim's vertical reach must exceed one chunk, or walkers are stalled at every vertical chunk edge whatever the load rate; content refuses less.
- The sim's reach is larger than what a step waits for, so it loads ground ahead of walkers: the base set's (16 m vertical) grows it from 75 to 125 chunks around each player, and with it eight diverging walkers on rob1 were stalled on none of 2400 walking ticks.
