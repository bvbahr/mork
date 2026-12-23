---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - '`server/src/mobs.rs#Mob` makes `hunt` and `sight` optional, and `server/src/sim.rs#Sim::step_mob` skips perception when a mob has no `hunt`/`sight`.'
  - '`server/src/sim.rs#Sim::register_mob` and `core/src/content/server.rs#ServerContent::resolve_mob_spawns` allow spawning any non-player kind (including `wander`-only kinds).'
  - A server module test spawns and steps a `wander`-only kind without `hunt`/`sight` and proves it wanders cleanly.
---

# task/passive-mobs

## Purpose
A mod's content may declare a peaceful creature that only wanders, and the server can place it.

## Scope
In: spawning, stepping, saving and restoring kinds without a hunt or a sight.
Out: new behaviour for such kinds, shipped kinds, content's own rules.

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-IVCEKS322SZIR4NZ Decouple Mob and mob spawning from requiring hunt and sight

### Why
`core/src/content/actors/validate.rs#KindContent::validate` models `wander` as an independent optional mechanism and accepts a passive kind with `wander` and no `hunt` or `sight`, matching `D-3POLEMZNRYHNLS6C`, `D-JVZKFAZKHJMQBQBJ`, and `PILLARS.md`. However, `server/src/mobs.rs#Mob` stores non-optional `sight` and `give_up_ticks`, `server/src/sim.rs#Sim::step_mob` unconditionally calls `perceive_targets`, `server/src/sim.rs#Sim::register_mob` rejects kinds without `hunt`/`sight` (`SpawnMobError::NotAHunter`), and `core/src/content/server.rs#ServerContent::resolve_mob_spawns` refuses `world.mobs` entries without `hunt`. Valid `wander`-only kinds are therefore unspawnable.

### Done-when
- `server/src/mobs.rs#Mob` makes `hunt` and `sight` optional, and `server/src/sim.rs#Sim::step_mob` skips perception when a mob has no `hunt`/`sight`.
- `server/src/sim.rs#Sim::register_mob` and `core/src/content/server.rs#ServerContent::resolve_mob_spawns` allow spawning any non-player kind (including `wander`-only kinds).
- A server module test spawns and steps a `wander`-only kind without `hunt`/`sight` and proves it wanders cleanly.

### Notes
- Filed from overarching review 46, finding 1 (`review-overarching-2026-12-14.md`).


## Next
A coder works on task/passive-mobs, from task/tiers-promotion (0b13450e); then its review, and the merge after tiers-promotion.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
