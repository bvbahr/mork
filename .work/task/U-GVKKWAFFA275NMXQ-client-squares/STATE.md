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
Step 4a (what the client holds follows the squares its view touches) is reviewed, verified and in building-plans since 392037779. Step 3 (slots in lent room) is being built on `task/square-room` from 7e71ec0e2, brief `briefs/client-squares-3.md` on the shelf. Then 4b (the client's four slots; it also gates the mesh and column jobs of chunks on their way out, and measures what the walk after a look costs) and 5 (the old store goes).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 4a, 392037779 in building-plans (2026-12-28): the gate passed on the merged tree, 3,338 tests; astra's review found one medium and one low, both mended and verified (`briefs/client-squares-4a-review-answer.md` on the shelf).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: a C API test can't read the command queue of a core made by `init`: the network runtime (`core/src/net/client.rs#drive`) takes the commands
