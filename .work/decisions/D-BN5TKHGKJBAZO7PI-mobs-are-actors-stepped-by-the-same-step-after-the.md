---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you add mob state, a mob brain or a new kind of actor
  - you change the tick's order
refs:
  - server/src/mobs.rs#Mobs
  - server/src/mobs.rs#Mob
  - server/src/sim.rs#step_mobs
  - server/src/sim.rs#step_mob
---

# D-BN5TKHGKJBAZO7PI Mobs are actors stepped by the same step, after the players and in id order

## Context
Before the zombie, only a seat stepped. Every actor plays by the same rules (D-PEN2IMC2LDAPWBO2), and the horde will add many mobs, tiers and flow fields later.

## Decision
A mob is an actor in the same table, stepped by the same `movement::step` from a `MoveInput` its brain writes where a pilot writes a player's. Players step first, then each mob in actor-id order perceives, thinks and steps. What a mob has beyond an actor lives in a server mobs table keyed by actor slot.

## Why
One step for all keeps mobs under the same collision and habitus rules as players. Players first means perception sees this tick's positions, and a fixed order keeps the sim deterministic per build (D-276Z5EFVMZJ73CIW). Extra state in a slot-keyed table is D-JVZKFAZKHJMQBQBJ's plain data, so the horde adds tables and systems rather than rewriting the actor.

## Consequences
A mob reaches clients as an ordinary actor record of its kind, so replication needs nothing new. Activity tiers and flow-field steering arrive as more tables and systems beside the mobs table.
