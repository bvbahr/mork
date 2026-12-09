---
created: 2026-12-09
priority: '3'
---

# B-V6UF4E36PVWV4WAG The server's generation work is timed on its thread's CPU

## Why
D-NBONQOCRU2UWE2FN times a thread's own work on its CPU, and task/pump-cpu moved the pump, actors' pump and worker jobs there. The server's generation work (`world_work`, server/src/generation.rs) is still timed on the wall clock, so WORLD_WORK_P99_LIMIT judges the scheduler on a loaded host, as PUMP_P99_LIMIT did before (L-2F3F3OPZ7SQ2PKS6).

## Notes
From task/pump-cpu's review. Time it on the generation thread's CPU through `thread_cpu::since`, with a wall reading beside only if the load deadline needs one; WORLD_WORK_P99_LIMIT follows; count what goes uncounted, as the pump now does.
