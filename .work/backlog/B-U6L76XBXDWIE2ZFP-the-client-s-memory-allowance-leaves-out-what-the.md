---
created: 2026-12-23
priority: '2'
---

# B-U6L76XBXDWIE2ZFP The client's memory allowance leaves out what the actors' renderer keeps

## Why
The renderer keeps a sphere table per kind and seven arrays the size of the actor capacity (boxes, placements, instances, bounds, beam proofs) from task/lit-draw on, and neither the session planner nor the budget ledger counts them. A client near its allowance can accept a session it cannot hold and fail its allocations after the join.

## Done-when
- The planner and the frozen-memory report count the renderer's CPU storage from the loaded kinds and the actor capacity, once and not again at a rejoin.

## Notes
Review 79's finding 2 (medium), against D-PSG42SGCEEZ762OS and D-VJ4AJBXXRDPTBKNA. client/src/actors_render.c, client/src/actors_scene.c, capi/src/plan.rs, client/src/report.c. Resident memory stays a separate measurement; B-56DUG4CY5MCM63NZ is the core's own heap and another matter.
