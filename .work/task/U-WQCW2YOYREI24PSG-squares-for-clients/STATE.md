---
phase: initialize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - A client in play asks for no ground until it knows where its player stands, and one that asks for land far apart delays neither the simulation nor another player's own view
  - The client's chunks, meshes and prediction read their squares from room taken when the session starts, the frame never waits for a square, and a session ends with no work left behind
  - The old store of squares is gone from the server and the client
---

# task/squares-for-clients

## Purpose
What a client asks for is answered without holding up the simulation, and the client keeps its own squares in room of a fixed size.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Its short design is being written (`briefs/squares-clients-design-brief.md` on the shelf), from the design's steps 6 to 8. It settles when a client in play first asks for ground, as the first design let it ask round its configured viewpoint before it knew where its player stands. Then a review of the design. The code begins after task/squares-in-sim.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
