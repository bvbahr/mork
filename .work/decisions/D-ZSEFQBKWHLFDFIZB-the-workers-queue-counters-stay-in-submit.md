---
status: accepted
date: 2026-12-11
read_if:
  - removing or changing the workers' queue counters
  - the cost of submit
refs:
  - core/src/workers.rs#submit
  - tools/harness/src/trial/logs.rs#Queue
---

# D-ZSEFQBKWHLFDFIZB The workers' queue counters stay in submit

## Context
The workers' queue counters (`refused`, `most_out`) add one relaxed load and a branch to each `submit`, a store when the high-water rises and a load and store on each refusal. Their cost was unmeasured.

## Decision
They stay.

## Why
Their cost is inside the noise: the view trial's join on the reference machine, with and without them (ABBA, 20 runs, all counted), differs by +19 ms at 160 m and -11 ms at 192 m against standard deviations of 84 to 194 ms, and a generous bound is under about 1 ms a join. They are the trial driver's only view of queue pressure.

## Consequences
Removing them would take the trial's queue figures with them; a bench of `submit` would be needed to see a cost the join cannot (task/queue-counters).
