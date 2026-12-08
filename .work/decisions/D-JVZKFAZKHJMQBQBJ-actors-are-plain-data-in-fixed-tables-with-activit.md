---
status: accepted
date: 2026-12-04
read_if:
  - you add an actor kind or an activity tier
  - you store, spawn or address actors
  - you replicate or save actors
refs:
  - core/src/actors/table.rs
supersedes:
  - D-IIQJMHS2Y7SOJCDB
---

# D-JVZKFAZKHJMQBQBJ Actors are plain data in fixed tables, with activity tiers by distance in the interest volume

## Context
Skelly's unloaded zombies became regional hordes. mork adds multiplayer, verticality (basements, storeys, mountains) and a target of hundreds of actors smooth on the reference machine (D-RT4GMB2MWNBOLGCO).

## Decision
- Actors live in a hand-rolled ECS with a fixed set of mechanisms: each mechanism is a fixed-capacity table keyed by generational actor handle, and systems run in one explicit order. A content kind selects mechanisms and their values; a new mechanism is code. No archetype ECS library.
- A player is an actor whose controller is a client's input (D-PEN2IMC2LDAPWBO2).
- Activity tiers follow position only, as distance in the 3D interest volume:
  - full near a player;
  - reduced and staggered further out in the volume;
  - abstract regional hordes outside every player's volume.

## Why
- Plain data and tiers keep hundreds of actors within budget and deterministic per build. Tiers that follow position, never load timing, are skelly's lesson.
- An archetype ECS buys runtime composition that mork's size (hundreds of actors, a few dozen mechanisms) does not need, and costs what mork holds dear: entities move between tables (against static allocation), schedulers reorder systems (against determinism), arbitrary component sets complicate saves, and its queries do not cross the C boundary. Fixed mechanism tables keep composition by content while sizing at freeze and exposing flat views.
- Revisit if the mechanism count grows past what explicit ordering keeps readable.

## Consequences
- Abstract hordes keep moving whether or not any player is joined; that follows from D-ACRGUUGY43XFEXGW.
