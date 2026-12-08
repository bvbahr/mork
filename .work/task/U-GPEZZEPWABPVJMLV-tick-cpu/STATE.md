---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - ServerStats publishes per-tick sim-thread CPU time beside wall time, on linux and windows
  - Every test and judgement that reads the tick budget reads CPU time; wall time is reported, not judged
  - D-CBCY4M2MH23FPM7A's refs point at the code that carries it; CI green on linux and windows
---

# task/tick-cpu

## Purpose
The 8 ms tick budget reads the sim thread's CPU time, with wall time beside it as the host's health (owner, tick-clock = cpu).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-7ITDDRXCNE5WEZ4V (perf) Record the server's tick busy as thread CPU time beside wall time

### Why
The tick's busy time is wall time, which on a loaded host or beside in-process test clients is mostly the scheduler's (L-2F3F3OPZ7SQ2PKS6); the 8 ms budget cannot tell the sim's own work from waiting for a CPU.

### Notes
perf. Read the sim thread's CPU time (/proc/thread-self/schedstat or the thread CPU clock) per tick and publish it beside the wall time in server/src/stats.rs#ServerStats. Owner, overarching-2 sheet (tick-clock = cpu): the 8 ms tick budget reads the sim thread's CPU time, and wall time is published beside it as the host's health (D-CBCY4M2MH23FPM7A). The tests and judgements that read the tick's busy time move to the CPU time with it (B-LCRKFUSRH743OFQ5, B-5MJ655G37MPYXPNP).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
