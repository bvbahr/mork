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
DESIGN.md is ready, and what the build waited for, bashing's steps 2 to 4, is on main since 131820b7: it goes to a coder at the next free slot, on a branch of its own from main. The design was reviewed against bashing's branch as it is to land (f0135758): both faults are real there. A check closed the four findings and found one more, that a hold given up refused the desk a spawn for one tick too long. Its mend is the checker's own, to read the knocks before the desk is served. Nobody has looked at that since, so the code's review does, and the last test in the design's table shows it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
