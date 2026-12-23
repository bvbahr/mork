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
The owner chose the dark look, and it is in the content on task/aim-highlight. The branch waits for its turn: main in, CI and the merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Built on task/aim-highlight (6e0e47cf): the core's walk names the side it met, one shader-made draw after the terrain lays the mark on the block's edges, the look is content (look.crosshair.block_mark). 18 faults put in, each fails a test; check, analysis and the suite pass, the Windows build builds. 62 frames of the real client by day, night and below ground: light reads in all twelve views, dark nearly goes at night, face hides the block's extent; nothing drawn at the sky or with the crosshair hidden. Not covered by a test: the condition in window_main.c; the far cave views stand under the night sky.
- frame-build on the reference machine at 6e0e47cf, clean run, 2,583 frames: GPU p99 8.2 ms of the 14 ms budget, terrain 5.5 ms, the frame's CPU 3.3 ms. To be run again after the review's fixes.
- The fix round (cd5433d1, 6270f591, aefebfe8, c4ad29fc): the aim is taken along the facing the frame is drawn with, and a build goes to the block the frame before showed; an eye inside a block sees its outline; a refused shader is named; window-ui looks for the mark in two shots it took already. check, analysis and the suite pass on the tip. Each fault put in failed a test, the broken shader's by hand only. No picture on a slope, as ramps are closed on main.
- Verification of the fixes: the order of aim and build and the refused shader are closed. Two findings are left, both small by their cost, and are one backlog item: the mark for an eye inside or on a block, which only flying reaches, and an option a scripted run should refuse. A third asked for evidence that was in this file on main and not on the branch.
- The reference machine at c4ad29fc, frame-build, clean, exit 0, 2,911 frames: GPU p99 7.7 ms of 14, terrain 5.5, frame CPU 3.1. The run before the fixes read 8.2, 5.5 and 3.3.
- The owner chose from the real client's frames (2026-12-23, sheet aim-highlight): dark, and no exception for full darkness. The look on the branch has the values those frames were drawn with.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: to lay something over a block, scale it toward the eye; grown past the block it goes under its neighbours
- [x] decision: the look the owner chose, and no aid for the dark (recorded)
- [ ] backlog: the mark follows the full voxel on slopes
