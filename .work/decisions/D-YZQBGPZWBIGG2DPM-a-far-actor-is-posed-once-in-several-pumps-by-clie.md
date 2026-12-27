---
status: accepted
importance: structural
date: 2026-12-22
read_if:
  - you change how often actors are posed, or world.actor_pose
  - far mobs look choppy
  - actors-pump goes over its frame share
refs:
  - core/src/actors/table.rs#Table::pump
  - core/src/actors/rigs.rs#Rigs::is_far
  - core/src/content/client.rs#ActorPoseRate
---

# D-YZQBGPZWBIGG2DPM A far actor is posed once in several pumps, by client content

## Context
The actors pump is the client's largest main-thread system with 256 actors in view, and most of its work is composing poses.

## Decision
Beyond a distance the client's content sets, an actor is posed once in several pumps, each on a phase it keeps while it is far. Placement, level of detail and light still follow every pump, but for the yaw of a mob that can turn its legs: that is held with the pose, since the pose's turned legs are right only for the yaw it was made for and would swing over the ground with any other. The server and the sim know nothing of it. The owner judged the held poses fine at 35 m, every second pump (2026-12-17, drive-calls/2026-12-17-demo-looks).

## Why
- A far actor's pose is the smallest thing on screen, so the saving is taken where it shows least.
- A phase given on entering the far crowd, the least held one, spreads the work evenly whichever rows the crowd stands in. A phase taken from the row did not, and an uneven share is a spike.
- It is content, so choppiness is answered by a larger distance or by posing every pump, not by code.

## Consequences
A pump's cost depends on how much of the crowd is near. The bench's far framing holds only far actors, so its figures are not a bound for a crowd around the player: the near framing's runs measure that one (D-SMS3YQGY5HXLLELU).
