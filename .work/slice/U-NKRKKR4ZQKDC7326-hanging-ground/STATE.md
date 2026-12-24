---
phase: initialize
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - Ground that digging leaves with nothing under or beside it does not stay hanging in the air
---

# slice/hanging-ground

## Purpose
Ground that is dug out from below no longer stays hanging in the air. The owner, 2026-12-23, on the sheet look-ground: "overall looks good; but we need to fix the ground left hanging in its own slice".

## Scope
In:
- natural ground cut off by digging, on the faceted ground (D-BBQJOQ6UQIO44Q34): slivers and fins whose foot is dug away, and larger pieces
- what becomes of such a piece, which is the owner's to choose: it goes with the dig, crumbles, or falls
Out:
- the faceted ground itself, which has to be on main first
- buildings that lose their support, unless the owner wants them in

## Context & constraints
- Nothing in mork falls today: a block with nothing under it stays. The sheet said so beside the option the owner picked, and that changing it is a job of its own.
- On the trial, digging marks the voxel dug and the slivers it owns, at most seven voxels (task/look-study's DESIGN.md, "The ground"). What is left hanging is what belongs to another voxel, or a piece whose foot is gone.
- Finding out that a piece hangs is a search through the ground around a dig. It needs a bound, since the tick has 8 ms at p99, and an answer for a piece that reaches into chunks nobody holds.
- The server decides it and every client sees the same. An edit of many voxels is new to the wire and to prediction.
- The criterion is the owner's words made checkable. Anything added to it goes to the owner.
- The generator will make hollows of its own: caves, and road tunnels with 4 m of rock over them (D-JAL54OMCQ5UU347O). Ground over one counts as held though nothing is under it, and only digging can cut it off. What becomes of the road when a player digs that rock away is to be said here.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Not started: it waits for the faceted ground. First is a sheet with pictures of what may become of a hanging piece, small and large.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
