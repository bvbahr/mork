---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
awaiting: owner
success_criteria:
  - The owner has set the frame rate and render resolution rob1 must hold
  - A decision records the budgets on rob1 (client frame CPU and GPU, server tick, memory per process and session, bandwidth per player, startup and join), each naming how it is measured
  - The founding spikes' rob1 numbers are placed against the budgets, naming which gaps must close inside shared-world
---

# task/budgets

## Purpose
The yardstick every slice measures itself against (D-N7G7P7MV55V2NHX2), set on the reference machine (D-RT4GMB2MWNBOLGCO).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-7527E3UPP5BZY33U Record the game's performance budgets on the reference machine

### Why
Perf gaps need a yardstick (D-N7G7P7MV55V2NHX2). The spikes measured terrain, actors and UI on the RTX 3080 Ti, turd1's Iris Xe and the rob1 reference (Radeon HD 8890M); on rob1 terrain plus crowd already take about 13 ms of GPU time.

### Notes
The owner may adjust the reference target, and optimisations may move the numbers first. Budgets to set: client frame (CPU and GPU), server tick, memory, bandwidth per player, startup.


## Next
awaiting the owner's frame rate and render resolution for rob1, asked on /opt/coding/share/mork/drive-calls/2026-12-04-budgets.ask.json; then write the budgets decision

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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
