---
phase: execute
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
Steps 4a and 3 are in building-plans (392037779, 315a29ff7). Step 4b (the client's four slots; it also gates the mesh and column jobs of chunks on their way out) is being built on `task/client-slots`, brief `briefs/client-squares-4b.md` on the shelf. It isn't merged before the looks lead's light steps 1 and 2 without that lead's word. Then 5 (the old store goes) and the walking run that counts.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 4a, 392037779 in building-plans (2026-12-28): the gate passed on the merged tree, 3,338 tests; astra's review found one medium and one low, both mended and verified (`briefs/client-squares-4a-review-answer.md` on the shelf).
- Step 3, 315a29ff7 in building-plans (2026-12-28): the gate passed on the merged tree, 3,341 tests, the suite in 148 s; astra's review found nothing at medium or above, its three low findings are mended (e685c7a1c). A slot takes 62,720 bytes in lent room and a maker 120,192, so four and one take 370,944 with the base game's room (292 buildings, 584 doors). A chunk of ground costs what it did: three pairs in turns, -8 to +4 %.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: a C API test can't read the command queue of a core made by `init`: the network runtime (`core/src/net/client.rs#drive`) takes the commands
