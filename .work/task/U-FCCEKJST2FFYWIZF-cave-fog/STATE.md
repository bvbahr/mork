---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-11
awaiting: owner
success_criteria:
  - 'Daytime shots of a lamp- or glow-lit cave wall at a distance, today''s fog against fog darkened by the place''s sky light, on the reference machine''s GPU, on an owner sheet (owner: shots-first, 2026-12-11-open-calls)'
  - The owner's pick is in the code, or the item is dropped on keep; check, test and CI green
---

# task/cave-fog

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-VRP67MFGP7V6DLPL Darken fog in caves

### Why
Far cave walls glow sky blue, against the darkness the game rests on (D-DN5S2O3ILYK6OQWP: black without light). The owner judges the look.

### Notes
Unlit fog is black since task/day (client/src/sky.h's fade, used by terrain.c), so dark cave walls no longer glow. Left: lit cave surfaces still fade toward the sky colour; whether lit fog should depend on sky exposure (the spike darkened fog by sky light) is the owner's look call.
- Asked on drive-calls/2026-12-11-open-calls (dert shelf), question cave-fog; shots-first recommended.


## Next
Awaiting the owner: the day fog's before and after (branch worktree-agent-a8c79324f38503c08, change f8238315), asked on drive-calls/2026-12-11-cave-fog (dert shelf). On darken: measure the frame cost with mise run deploy <unit> scenarios, then merge; on keep: drop the branch; on darken-softer or thin-fog: a second round of shots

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
