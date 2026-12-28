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
All of it is in task/building-plans at 99d0f280a. It closes when the new ground goes to main. The client's own four squares, and the end of the old store there, are task/client-squares (U-GVKKWAFFA275NMXQ).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1, a client in play waits for its place (f485814e1, in task/building-plans at 8cbc3c1a5): reviewed, nothing at medium or above (`briefs/squares-clients-step1-review-astra.md`). Four tests of the visit and one of the core's reset at a new welcome, each seen to fail. 2804 tests, check and analysis pass. On `new-ground` from the player's eyes it looks once, at the chunk that holds the player, and never at the configured centre 380 m off.
- Step 2, the server answers from the squares' slots and refuses a chunk whose squares it doesn't have (in task/building-plans at 99d0f280a, 2026-12-28): reviewed and its fixes verified, and nothing at medium or above in the replica's last fix. Gate passed at 059693f4e, 3313 tests, and 2922 on the shipped view; only the bench changed after it.
- Eight who join at once beside 256 bodies, on the reference machine at ecce57594 (2026-12-28, 5 of 5 passes, others at most 0.1 % of its CPU; log in the shelf's `squares-for-clients/`): no square of 32 late in any pass, none longer than 9.7 ms, no tick skipped, the last let in 67 ticks after all asked, of 70. The tick's CPU at p99 stays at 3.3 ms or less while they join and fly off.
- 512 refusals cost 165 µs of a tick at the median (p99 174 to 245) where as many answers cost 635 (`briefs/squares-clients-server-cost-rob1.txt`).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
