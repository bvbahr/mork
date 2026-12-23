---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you add a way to spawn or remove a mob
  - you change the desk's mob requests or the mobs' room
refs:
  - server/src/sim.rs#spawn_mob
  - server/src/sim.rs#spawn_content_mobs
  - server/src/desk.rs#SpawnMobError
  - server/src/desk.rs#DespawnMobError
  - server/src/actors.rs#ActorHandle
  - core/src/content/server.rs#mob_room
  - core/src/content/server.rs#resolve_mob_spawns
---

# D-SRAKWAAKX66M42PW One spawn for mobs, from new-world content and the desk, within the room players leave

## Context
A new world needs its zombie, and a scenario phase needs a mob where and when it starts and gone after, so the shared world's other phases measure what they did before. D-REPCQO4RHZF3I3F3 has content place mobs only in a new world.

## Decision
`Sim::spawn_mob` is the one way a mob is stood. Its callers are server content's keyed `world.mobs`, in sorted-key order, and the operator desk. The desk's spawn and removal keep the desk's queue and budget, return typed errors, and remove only a mob whose handle (slot and generation) matches. Mobs hold at most `capacity.actors` less `capacity.players` slots.

## Why
One path means content spawns and test spawns stand a mob by the same search. A keyed map is what D-KXNRJ3JUHPPXMNEZ asks of entries a patch can target, and sorted keys are a deterministic order. Matching the full generation of the handle keeps a stale handle from removing the slot's new occupant; the wire's five-bit incarnation is only a projection of it and is not this guard (D-WVI7RZ4E2DOVIKAN). And refusing players means the desk can never unseat one. The room bound means a mob never takes the place a joining player needs.

## Consequences
A game spawn rule (B-P4QVZO3FSG7XQSKZ) and any further spawner go through the same spawn and the same room. Any kind but the player's can be spawned, one that only wanders too: the spawn, the restore of a save and the server's start ask one rule, `ServerOptions::mob_habitus`.
