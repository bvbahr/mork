---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you change when a mob's chase stance is shown
  - you change a mob's target, last-seen or give-up rule
refs:
  - server/src/sim.rs#step_mob
  - core/src/protocol.rs#CHASE_FLAG
  - server/src/sim.rs#tell
  - capi/src/remotes.rs#Remotes
---

# D-2W3D3VATSZJSG4YY A mob is told chasing for as long as it holds a target

## Context
The chase stance is the one thing a client cannot infer from an actor's state, and the owner wants it shown so a player can tell being hunted from being passed by (owner, 2026-12-11). It rides an idle bit of the last-build byte (D-WVI7RZ4E2DOVIKAN).

## Decision
A mob is told chasing while it holds a target, whether it sees it now or is walking to where it was last seen, and clear once it gives up or drops the target.

## Why
A mob walking to the last seen position is still hunting the player, so clearing the stance the moment sight is lost would tell the player they are safe while they are not. Tying it to the held target gives one source for both the brain and what players see.

## Consequences
The walk clip hides the stance while a mob moves fast, so speed and pauses tell a hunt while moving (D-XHG43SCZO5D6CRO3).
