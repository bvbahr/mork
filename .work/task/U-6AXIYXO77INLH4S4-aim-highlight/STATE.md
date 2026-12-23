---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - The block a break or a placing would hit is marked in the world while the crosshair's reach holds one, on the very voxel and face the core's aim names, and nothing is marked otherwise
  - The mark reads by day, by night and in a cave, on near and far blocks in reach, and its look is the client's content
  - The owner has chosen the look from frames the real client drew
  - The frame stays within its budget on the reference machine
---

# task/aim-highlight

## Purpose
A player sees which block, and which side of it, a break or a placing will hit.

## Scope
In: the mark on the aimed block, its look in the client's content, frames of two or three looks for the owner
Out: what aim reaches and how builds are judged (D-6YBFH3WEBI7SLHEA), previews of the block to be placed, slopes

## Context & constraints
The core already works out the aim, and the crosshair changes colour with it (`screen_text_crosshair`, `dig.c`). The mark takes that answer and works out none of its own.

### Origin
Promoted from backlog: B-RK5XBWD3FK5VBUOA Highlight the block the player aims at

### Why
Without it a player cannot tell which block a break or a placing hits.

### Notes
Owner's taste on the look.


## Next
- An Opus coder builds it on task/aim-highlight; then review, and the owner's choice of look by sheet.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
