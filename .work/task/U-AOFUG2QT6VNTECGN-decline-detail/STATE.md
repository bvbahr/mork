---
phase: execute
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'every decline reason logs on both sides (server and client) what differed: the two digests or versions, and where known the content file, value or pack; the player''s on-screen text stays the plain one (D-WKXBE4UQWRSC7MZS)'
  - a test per reason reads the detail from both logs
  - CI green on both jobs on the branch merged with main
---

# task/decline-detail

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-UOVBSSBHBHYQDJST A declined join logs its detail on both sides

### Why
The owner (declines sheet, 2026-12-09) wants a declined join to say in detail why, in the log, so the operator and the player can find the issue (D-WKXBE4UQWRSC7MZS).

### Notes
Each decline reason (protocol digest, worldgen version, structural and full content, asset packs, content unusable, server full) logs on both sides what differed: the two digests or versions, and where known which content file, value or pack. Lands with cache task 5 (content-fetch), which sends the decline, or before.


## Next
Coder on task/decline-detail.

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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
