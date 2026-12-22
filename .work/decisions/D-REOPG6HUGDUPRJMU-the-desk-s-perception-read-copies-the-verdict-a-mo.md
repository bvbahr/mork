---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you write a test that judges whether a mob saw a player
  - you change the desk's state reads
refs:
  - server/src/mobs.rs#Verdicts
  - server/src/sim.rs#perception
  - server/src/desk.rs#PerceptionReply
  - server/src/actors.rs#ActorHandle
---

# D-REOPG6HUGDUPRJMU The desk's perception read copies the verdict a mob reached, and tests judge lit and dark by it

## Context
A test must judge whether a player was dark to the mob. The client's figure light is computed from the chunks that client holds, so it can miss an emitter the server holds, and it trails its own relighting.

## Decision
The server keeps the verdict each mob reached for each target it evaluated, and the desk's read returns the verdict of that player's last look with the look's tick, beside the last completed tick, never one recomputed for the read. Before the first look it answers not evaluated. Any actor may be named as the target, but mobs evaluate only players, so for any other target the read answers not evaluated.

## Why
The server's own assembled inputs are the authority on a hunt; recomputing from the mob's current pose would answer a question the mob never asked. A read must never make the sim wait. Stamping each verdict with both handles' generations (`ActorHandle`) keeps a reused slot from answering for its new occupant.

## Consequences
The verdict table grows with the square of `capacity.actors`, which the horde's actor counts must account for. A test tells a fresh verdict by its look's tick. It judges a read only when its target was evaluated with its inputs available, so "not chased" cannot pass because perception had nothing to read.
