---
phase: initialize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - The client's chunks, meshes and prediction read their squares from room taken when the session starts, the frame never waits for a square, and a session ends with no work left behind
  - The old store of squares is gone from the server and the client
---

# task/client-squares

## Purpose
The client keeps the squares of the new ground's map in room of a fixed size, as the server does, instead of keeping every square it ever visited.

## Scope
In: section 3 of the design (`briefs/squares-for-clients.md` on the shelf) and its steps 3, 4a, 4b and 5: slots in lent room, what the client holds follows the squares its view touches, the client's four slots, the old store goes; the client's half of the run that counts
Out:
- when a client first asks, and what the server answers (task/squares-for-clients, which this was split from on 2026-12-27; the two criteria came along unchanged)
- how a square is made (task/square-table)

## Context & constraints
- It needs task/squares-for-clients and the roof's step 1d, since `core/src/world/ground.rs`, `core/src/workers.rs` and `capi/src/state.rs` are the looks lead's till then. How a square's buildings, doors and roads lie in lent room is for that lead to shape.
- Nothing is allocated after the start (D-PSG42SGCEEZ762OS).

## Next
A short design of its own, then its review. It begins from section 3 of the split design and settles first what the last check found open (`briefs/squares-for-clients-check-astra.md`):
- an answer thrown away while its chunk was on its way out leaves the entry waiting for a word that never comes, if the view turns back
- a view that turns back to a square still there gets no wake, so columns and meshes that waited for it wait for good

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
