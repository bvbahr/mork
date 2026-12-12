---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - the D3D11 backend draws actors with the same instanced palette path as GL, with its GPU spans, and no longer prints that it leaves them out
  - the Windows cross-build and CI windows job pass; mise run check passes
  - a shot from a Windows host (or the owner) shows actors drawn, or the task is gated on the owner for that look
---

# task/d3d11-actors

## Purpose
The Windows client draws the actors the GL client draws: the instanced palette draw and its GPU spans on D3D11.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-6AIAUXWVSCGRCF5S Draw actors on D3D11

### Why
Windows is a target (D-ZUBHZMHMKQ6HQSFA), and its client draws no actors, so a player on Windows sees an empty world around them.

### Notes
The Windows client composes no actors: only the GL backend has actor shaders, so D3D11 leaves them out with a message. Port the instanced palette draw and its GPU spans, and check it on a Windows host (B-62X67LUUJ2HQHUJN).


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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Scrapped without code: D3D11 has no world path for actors to join (D-URTLLUTTZOJWYH3K); the Windows world path is B-QIIXAJKYZDVFKWZY, the owner's call.
- 2026-12-12 phase execute → finalize
