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
Step 1 is being built, by `briefs/squares-clients-step1.md`, on task/squares-for-clients from task/building-plans at 982232cd7. Then its review. Step 2 after task/squares-in-sim.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
