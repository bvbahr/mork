---
created: 2026-12-08
---

# B-7ITDDRXCNE5WEZ4V (perf) Record the server's tick busy as thread CPU time beside wall time

## Why
The tick's busy time is wall time, which on a loaded host or beside in-process test clients is mostly the scheduler's (L-2F3F3OPZ7SQ2PKS6); the 8 ms budget cannot tell the sim's own work from waiting for a CPU.

## Notes
perf. Read the sim thread's CPU time (/proc/thread-self/schedstat or the thread CPU clock) per tick and publish it beside the wall time in server/src/stats.rs#ServerStats. Owner, overarching-2 sheet (tick-clock = cpu): the 8 ms tick budget reads the sim thread's CPU time, and wall time is published beside it as the host's health (D-CBCY4M2MH23FPM7A). The tests and judgements that read the tick's busy time move to the CPU time with it (B-LCRKFUSRH743OFQ5, B-5MJ655G37MPYXPNP).
