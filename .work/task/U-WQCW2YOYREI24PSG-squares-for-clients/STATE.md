---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - A client in play asks for no ground until it knows where its player stands, and one that asks for land far apart delays neither the simulation nor another player's own view
---

# task/squares-for-clients

## Purpose
What a client asks for on the new ground is answered without holding up the simulation or anybody else.

## Scope
In:
- step 1, a client in play asks for ground only once its player is placed (section 1 of `briefs/squares-for-clients.md` on the shelf)
- step 2, the server answers from the table and gives a client only the ground its own player's squares cover (`briefs/squares-clients-server.md`)
- the server's half of the run that counts on the reference machine
Out:
- the client's own squares and the end of the old store: task/client-squares, split from this on 2026-12-27 with the second and third criterion, after the check of the design found it too large to settle whole
- a camera far from its player: refused new ground; if one is wanted, it becomes an asker of the table of its own

## Context & constraints
- Step 1 stands alone. Step 2 needs step 5c of task/squares-in-sim.
- The server decides, and nothing about the world follows from a worker's speed (D-276Z5EFVMZJ73CIW).

## Next
Step 2, the server answers from the table (`briefs/squares-clients-server.md` on the shelf), is being built on the branch from 3e33d041d, the reviewed tip of task/squares-in-sim. Then its review, and the runs on the reference machine.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1, a client in play waits for its place (f485814e1, in task/building-plans at 8cbc3c1a5): reviewed, nothing at medium or above (`briefs/squares-clients-step1-review-astra.md`). Four tests of the visit and one of the core's reset at a new welcome, each seen to fail. 2804 tests, check and analysis pass. On `new-ground` from the player's eyes it looks once, at the chunk that holds the player, and never at the configured centre 380 m off.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
