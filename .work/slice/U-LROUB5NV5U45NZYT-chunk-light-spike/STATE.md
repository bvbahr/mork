---
phase: execute
parent: U-SRAXZKE7Q7EQXJKP
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - Relight, remesh and streaming costs for 16 and 32 cubed chunks are measured on this machine and on turd1 by one bench task, and the chunk size is chosen and recorded
  - Skylight in cubic chunks stays correct after an edit above the client's interest volume, and the mechanism (replicated column data or another) is recorded
  - A sim light model in the core answers how lit a point is, for server perception, and rendering never shows a point darker than the sim says
  - Night is pitch black without light, moonlit blue under open sky, and one shadow-casting flashlight has its frame cost measured on turd1
  - The bench and its tests fit the lean-cycle budget and run from mise tasks
---

# slice/chunk-light-spike

## Purpose
Choose the chunk size and the lighting model together, by measurement: relight, remesh and streaming costs for 16 and 32 cubed chunks, skylight across cubic chunks including edits above the client's interest volume, a sim light model the server can use for perception, and one shadow-casting flashlight. Throwaway code on branch spike/chunk-light; only decisions and learnings return.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
