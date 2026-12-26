---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you add a way to spawn or remove a mob
  - you change the desk's mob requests or the mobs' room
refs:
  - server/src/sim.rs#register_mob
  - server/src/sim.rs#despawn_mob_checked
  - server/src/sim.rs#spawn_mob
  - server/src/sim.rs#spawn_content_mobs
  - server/src/sim/herds/unfold.rs#try_unfold_one
  - server/src/desk.rs#SpawnMobError
  - server/src/desk.rs#DespawnMobError
  - server/src/actors.rs#ActorHandle
  - core/src/content/server.rs#mob_room
  - core/src/content/server.rs#resolve_mob_spawns
---

# D-SRAKWAAKX66M42PW One way in and one way out for mobs, within the room players leave; where one stands is its caller's to find

## Context
A new world needs its zombie, and a scenario phase needs a mob where and when it starts and gone after, so the shared world's other phases measure what they did before. D-REPCQO4RHZF3I3F3 has content place mobs only in a new world. Since then a saved world stands its mobs up again, and zombies come out of hordes and fold back into them.

## Decision
Every mob enters the world through `Sim::register_mob` and leaves it through `Sim::despawn_mob_checked`. The first asks whether the kind may be spawned, whether the mobs have room, and whether a slot is free, and only then the caller for a place. Mobs hold at most `capacity.actors` less `capacity.players` slots.

Where a mob stands is found by whoever stands it, and they differ on purpose: server content's keyed `world.mobs`, in sorted-key order, and the operator desk share `Sim::spawn_mob`'s search about a column; a restore has the place the save names; a horde looks over the generator's ground, out of every player's reach.

The desk's requests keep the desk's queue and budget, return typed errors, and remove only a mob whose handle (slot and generation) matches. Folding asks the desk nothing: it is the tick's own removal, with the same check of the handle.

## Why
One way in means that no caller can forget the room, a slot still held back, or what a mob carries besides its body. One way out does the same for what must be let go, and for a horde whose last member is gone. One search for all would be wrong: a horde comes out where no ground is held, which the content's search reads.

A keyed map is what D-KXNRJ3JUHPPXMNEZ asks of entries a patch can target, and sorted keys are a deterministic order. Matching the full generation of the handle keeps a stale handle from removing the slot's new occupant; the wire's five-bit incarnation is only a projection of it and is not this guard (D-WVI7RZ4E2DOVIKAN). And refusing players means the desk can never unseat one. The room bound means a mob never takes the place a joining player needs.

## Consequences
A game spawn rule (B-P4QVZO3FSG7XQSKZ) and any further spawner go through the same way in and the same room, and bring a search of their own only where none of these fits. Any kind but the player's can be spawned, one that only wanders too: the spawn, the restore of a save and the server's start ask one rule, `ServerOptions::mob_habitus`.
