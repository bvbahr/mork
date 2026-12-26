---
phase: initialize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - A replay with slow chunk threads gives the same world and the same moves when players leave and join, shown with an answer in flight
  - A player whose second join takes over their first session keeps their seat and character, also with every character's place taken and a newcomer whose gate comes first
  - A join that is given up while it waits leaves nothing held on the next tick
---

# task/leave-and-rejoin

## Purpose
When a player leaves, the tick alone decides what happens in the world, and not a thread's speed. And a player who takes over their own session, as after a lost connection, never loses their character to somebody else on the way.

## Scope
In: how the server takes a player out, frees their seat and lets their character go, and in which order it answers joins on the same tick.
Out: the table of map squares, though this comes before the server lives on it; what a full server tells a stranger; when a character may be replaced.

## Context & constraints
- Both faults are on main, read in the code at e7e49165 and not run. DESIGN.md says where. The first test for each shows the fault before it is mended.
- It comes before the server lives on the table (slice/faceted-ground, PLAN.md, point 3), since a square that goes when a player leaves would shift the same tick again. It needs nothing of the new ground, so it can land by itself and need not wait for bashing's first version as the ground does.
- It is built after bashing's steps 2 to 4 are on main, since those change `run_tick` too (the horde's lead, 2026-12-24). They see the design before it is built.
- D-76SZGSFVJWX72H5A (a rejoin after an orderly end is let in) and D-PLHL4VJV6T22U665 (a freed actor's slot is held back) hold on. With the swings, an actor whose last deed is unheard is due at once, and the held-back slot has to go with that.

## Next
Built by the horde's lead once the hordes on the new ground and the lit horde at arm's length are through, on a branch of its own from main, by the shelf's briefs/looks-leave-and-rejoin-build.md. The design holds with what main has since: hordes that come out on the tick, cracks told to each client, broken blocks. The brief's review (2026-12-26, briefs/leave-and-rejoin-brief-review-result.md) added the order among several holds, how the desk's refusal is judged and counted, and tests that prove they met their case. Nobody but a reviewer has looked at the mend that reads the knocks before the desk is served, so the code's review does, and the row of the player who gives up shows it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
