---
created: 2026-12-08
priority: '3'
---

# B-3NCM2M2I7ER7NRNT The core times its main-thread scopes (pump, actors' pump) on the thread's CPU, as the tick is

## Why
TODO: the need or problem, and who has it.

## Notes
- Performance work (overarching review 5, finding 1). D-NBONQOCRU2UWE2FN says main-thread scopes count the thread's CPU time, but capi/src/timings.rs's Pump and ActorsPump are wall (capi/src/state.rs#pump, #pump_actors time them with Instant::now()), and server/tests/world.rs's PUMP_P99_LIMIT holds that wall time. core/src/thread_cpu.rs#used now exists; record both from it, wall beside only where a use is named; PUMP_P99_LIMIT follows. EditShown is a latency and stays wall.
