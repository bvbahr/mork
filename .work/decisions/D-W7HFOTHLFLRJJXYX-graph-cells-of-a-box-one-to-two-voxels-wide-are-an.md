---
status: accepted
date: 2026-12-18
read_if:
  - you change a body class's box or the graph's anchors
  - a body fails to path through a generated door
refs:
  - server/src/nav/class.rs#BodyClass
  - server/src/nav/graph.rs
---

# D-W7HFOTHLFLRJJXYX Graph cells of a box one to two voxels wide are anchored at voxel corners

## Context
Generated buildings have two-voxel doors, and movement walks them off-centre. A graph anchored at column centres needs three clear columns for zombie_1's 0.7 m box, so it had no cell in the door and no route through it.

## Decision
A body class whose box is wider than one voxel and at most two wide anchors its cells at voxel corners. Every place the box stands has a cell at one of the four corners of its column, a two-voxel gap holds a lane of cells and a one-voxel gap none. The lattice is decided from the box alone.

## Why
- The owner ruled the real body kept (body-for-doorways = keep-real-body), over narrowing zombie_1 (about half the effort of the anchors) or a pill collider (several times it), so the graph had to reach the door as built.
- Corners need no stored offset, are the same on every run (D-276Z5EFVMZJ73CIW), and keep the graph's soundness: it misses routes and never invents them.
- Variable off-centre anchors stay the fallback should a proof ever find a route only they admit; none has.

## Consequences
- Four levels a column for zombie_1, whose height bounds them (`BodyClass::levels`: each class's own count), which sizing counts.
- A door of one voxel is closed to this body, as it is to movement.
