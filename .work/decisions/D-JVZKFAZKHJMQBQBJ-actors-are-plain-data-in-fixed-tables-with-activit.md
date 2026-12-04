---
status: accepted
date: 2026-12-04
read_if:
  - you add an actor kind or an activity tier
  - you store, spawn or address actors
refs:
supersedes:
  - D-IIQJMHS2Y7SOJCDB
---

# D-JVZKFAZKHJMQBQBJ Actors are plain data in fixed tables, with activity tiers by distance in the interest volume

## Context
Skelly's unloaded zombies became regional hordes. mork adds multiplayer, verticality (basements, storeys, mountains) and a target of hundreds of actors smooth on turd1.

## Decision
- Actors are plain data in fixed-capacity tables, one set of arrays per system, addressed by generational handles. A content kind selects mechanisms and their values.
- Activity tiers follow position only, as distance in the 3D interest volume:
  - full near a player;
  - reduced and staggered further out in the volume;
  - abstract regional hordes outside every player's volume.

## Why
Plain data and tiers keep hundreds of actors within budget and deterministic per build. Tiers that follow position, never load timing, are skelly's lesson.

## Consequences
- Abstract hordes keep moving whether or not any player is joined; that follows from D-ACRGUUGY43XFEXGW.
