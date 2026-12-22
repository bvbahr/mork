---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you change perception's memory or how often a light is computed
  - you add many mobs that perceive the same players
refs:
  - server/src/mobs.rs#LightCache
  - server/src/mobs.rs#looked_at
  - core/src/content/server.rs#validate_looks
  - server/src/mobs.rs#Looks
  - server/src/mobs.rs#CachedLight
  - server/src/mobs.rs#PerceptionScratch
  - server/src/actors.rs#ActorHandle
  - server/src/sim.rs#perceive_targets
  - core/src/world/perception.rs#BodyLight
---

# D-4OTYUR435IV4DNRU Each target's light is computed at most once a tick, into a bounded table keyed by actor slot

## Context
Several mobs may look at the same player in one tick, and a light flood over a 37-cubed box is the dearest part of perception. Steady ticks must not allocate (D-PSG42SGCEEZ762OS).

## Decision
A player is looked at on one tick of every `world.look_every_ticks` the sim runs, `looked_at(ran, id, every)`, so that players by their actor ids share the ticks out; a mob holds what a look told it until that player's next one. The interval is content, 4 in the base set (the owner, 2026-12-22, zombie-looks sheet, how-often = every-fourth), and no longer than any hunting kind remembers a player. One perception scratch, made at start, serves every target. Each target's light is kept per tick as one level per body voxel in a table of `capacity.actors` entries, stamped with the tick and the target's generation (`ActorHandle`), so the first mob that asks computes it and every later one reads it.

## Why
At 4 the looks cost a quarter of the dearest part of perception, for a sighting up to three ticks late; what that trade is worth is a set's to tune. With an interval past a kind's give-up, a mob woken by a noise could forget the player before it looked. The table bounds a look at one light per player whatever the number of mobs, which the measured hunt takes as its worst case, and a level rather than a lit bit is kept because the range a voxel is seen at depends on its level and the viewer's kind. Retaining each flood box instead would cost 37 cubed voxels a player for an answer that needs a few hundred levels.

## Consequences
A target is relit without repeating the world-light flood when its body and the residency revision match those of its kept world light; carried point lights still flood, any change to what residency holds invalidates the reuse, and a target that moves floods at each new voxel (B-YHZKS4NJBEIHOW4T).
