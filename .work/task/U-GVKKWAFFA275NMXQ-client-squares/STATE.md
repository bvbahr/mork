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
Step 4a (what the client holds follows the squares its view touches) is built on `task/client-squares` (675a68685) and has had its one review (`briefs/client-squares-4a-review-answer.md` on the shelf): one medium, two allowances of changes in a pump, and one low. The fix round runs; then the verification of the fixes alone, building-plans taken in, the gate, and the merge into building-plans. Step 3 (slots in lent room) is being built on `task/square-room` from building-plans 7e71ec0e2, brief `briefs/client-squares-3.md`. Then 4b and 5.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: a C API test can't read the command queue of a core made by `init`: the network runtime (`core/src/net/client.rs#drive`) takes the commands
