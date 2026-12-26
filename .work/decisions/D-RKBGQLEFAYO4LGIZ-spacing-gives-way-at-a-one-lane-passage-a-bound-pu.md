---
status: accepted
importance: structural
date: 2026-12-18
read_if:
  - you change soft separation, pack arrival at a door, or hard collision between actors
refs:
  - server/src/spacing.rs#moved
  - server/src/nav/graph.rs#Cell
---

# D-RKBGQLEFAYO4LGIZ Spacing gives way at a one-lane passage: a bound pursuer pushed by its pack moves by its wish

## Context
Soft separation in steering cannot pass the pack through a lane 0.3 m wide: at the door members stand in force balance, the wish cancelled by the push of one neighbour or the queue behind, and a bounded attempt at three scalings of the push found no robust setting that kept both arrival and spacing.

## Decision
Spacing gives way at a narrow passage. A pursuer bound for a cell in a one-lane passage, within a content-bounded number of cells of it and pushed by the pack, moves by its wish alone; everywhere else the push is joined to the wish. A hunter without routes that a wall held, and that steps to the door (D-DWQJH3EAM7R2VTTS), gives way only as far as the mouth: once its body is in the lane the push is back, and slows it without ever stopping it. One that walks straight in takes no such step, and is pushed as on open ground. The Separation criterion grades spacing outside the door zone, and only a push dropped from a place in the zone counts as giving way.

## Why
- The owner chose it (drive-calls/pack-door, door = squeeze; drive-calls/separation-criterion, adopt): the pack presses together at a door and spreads again after it, and open ground keeps its spacing.
- No hard collision between actors (call 9), so spacing stays a steering matter and a jam is resolved by whose push is dropped, not by who is blocked.
- At the mouth a push holds two bodies in balance; inside, the walls leave it only the way along, where it can part them. Two that entered on one tick came out as one body from one starting place in ten, over the owner's bound on spacing after the door. The owner took the push in the lane (2026-12-25, drive-calls/2026-12-25-lane-push, lane-push = take-it) knowing its price: those behind wait longer, and now and then one fewer gets through.
- The criterion fixes the zone in metres before the run and checks every dropped push against it, so the test does not grade the mechanism by its own notion of a door.

## Consequences
- Bashing built blocks to clear a door is not this; it stays D-3SOHCVQ423MB7P2D.
- Two that walk straight in from opposite sides can hold each other in the lane for good (B-NQVOBPSSJB3TJN3E).
- A queue that keeps the minimum in file through the lane is a refinement play has not asked for.
