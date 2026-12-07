---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - The shipped view reaches 128 m horizontally and 48 m vertically each way, with slots and mesh pages derived from the view, not stated beside it
  - Far terrain is drawn from coarse meshes without cracks against near terrain, shown in shots from the views the scenario suite flies
  - The far view holds terrain's GPU and CPU budget on rob1 in the views the scenario suite flies, measured with the stamped instruments
  - A view walking a straight line still holds its footprint with no allocation after freeze, and no main-thread system passes 3 ms while chunks arrive
---

# slice/fit

## Purpose
Slice 7 of shared-world's PLAN.md: the far view fits rob1. The view reaches 128 m horizontally and 48 m vertically (D-CBCY4M2MH23FPM7A) inside terrain's budget, through coarse far meshes, occlusion culling (B-32BZUWP7VQ3M5PNZ) and slots and mesh pages derived from the view (B-WJXZDGOVFF6R4WDU).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
A worker continues on slice/fit in worktree .claude/worktrees/agent-a6f05051b4c581bff: the horizon view and seam shots, a quiet-rob1 remeasure, frame and world on rob1 for criterion 4, the suite and check on the tip, mesh pages used against 72. Owner calls to gate at the end: connect-to-playable 16-17 s against 5 s, the session block at 138 MB from 22 MiB, the far terrain's look.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- In progress, rob1 frame-unsynced gpu-terrain p50/p99 against 7 ms: full detail at 039b71f 6.75/19.9 ms (12390 pages, load 6.75, disturbed); strip at ab28b1d 5.8/14.0 ms (load 2.2); coarse at 7855c60 4.6/5.9 ms (4535 pages, load 12-13, disturbed, to be repeated on a quiet rob1), pump p99 2.2 ms, frame CPU p99 2.4 ms; logs and shots under /opt/coding/share/mork/fit/

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
- 2026-12-07 approach: four vertices a quad as an instanced strip, then coarse cells of 2 and 4 voxels past 48 m and 96 m; a coarse cell is solid if any voxel in it is, and a face toward another chunk is hidden only by that chunk's real voxels, so levels cannot crack
