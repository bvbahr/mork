---
created: 2026-12-14
---

# B-IVCEKS322SZIR4NZ Decouple Mob and mob spawning from requiring hunt and sight

## Why
`core/src/content/actors/validate.rs#KindContent::validate` models `wander` as an independent optional mechanism and accepts a passive kind with `wander` and no `hunt` or `sight`, matching `D-3POLEMZNRYHNLS6C`, `D-JVZKFAZKHJMQBQBJ`, and `PILLARS.md`. However, `server/src/mobs.rs#Mob` stores non-optional `sight` and `give_up_ticks`, `server/src/sim.rs#Sim::step_mob` unconditionally calls `perceive_targets`, `server/src/sim.rs#Sim::register_mob` rejects kinds without `hunt`/`sight` (`SpawnMobError::NotAHunter`), and `core/src/content/server.rs#ServerContent::resolve_mob_spawns` refuses `world.mobs` entries without `hunt`. Valid `wander`-only kinds are therefore unspawnable.

## Done-when
- `server/src/mobs.rs#Mob` makes `hunt` and `sight` optional, and `server/src/sim.rs#Sim::step_mob` skips perception when a mob has no `hunt`/`sight`.
- `server/src/sim.rs#Sim::register_mob` and `core/src/content/server.rs#ServerContent::resolve_mob_spawns` allow spawning any non-player kind (including `wander`-only kinds).
- A server module test spawns and steps a `wander`-only kind without `hunt`/`sight` and proves it wanders cleanly.

## Notes
- Filed from overarching review 46, finding 1 (`review-overarching-2026-12-14.md`).
