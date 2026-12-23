---
phase: finalize
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - The visit recognises the replaced state while joining, with one classification of the cause.
  - A client check covers a first post-welcome view that is already Replaced, and asserts the replacement screen with no Retry.
---

# task/replaced-while-joining

## Purpose
A player whose character was taken up elsewhere while they joined is told so, and is not offered a retry that takes it back.

## Scope
In: how the visit reads the end of a connection while it joins (client/src/visit.c), and the screen that follows.
Out: the core's order of events, the texts, and what a replacement means, which is ruled.

## Context & constraints
The branch starts from task/slow-join (bedf9108), which changes the same step, and merges after it.

### Origin
Promoted from backlog: B-G3FYYWWTRAUQ6AI5 A replacement seen while joining is told as a timeout and offers Retry

### Why
Review 68 finding 1 (medium, verified): the core queues Connected and then Replaced, and capi can apply both before `visit_step` runs. `client/src/visit.c` sets the replaced cause only in VISIT_LISTEN and VISIT_LEAVE, so a replacement seen while joining waits out the deadline, is told as a timeout, and offers Retry, which can take the character back. That breaks the quit-only ruling on replacement.

### Done-when
- The visit recognises the replaced state while joining, with one classification of the cause.
- A client check covers a first post-welcome view that is already Replaced, and asserts the replacement screen with no Retry.

### Notes
TODO


## Next
Merged; harvested and closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 622d4210 and 89b057a9: the visit reads a replacement in one place, at every stage and before its time limit, and a replaced visit offers no retry; a server's close ends a join at once. client/src/visit_test.c covers a first view after the welcome that is already Replaced and asserts the replaced screen with no Retry; eight faults put in were each seen to fail a test. check, analysis and the suite pass on 89b057a9. In review.
- Merged as 18f0f93b (branch 83e26a58, CI 51351279630 green; main's CI 51354790350 green on its second attempt, the first stopped by a race in a test this did not touch, mended on task/near-horde-judged).

## Harvest
- [x] learning: the core can apply several connection events before one step of the visit, so how a connection ended is read whatever the stage, and not only by the stage that expects it
- [x] backlog: a replacement that arrives after a join has timed out leaves the failure screen's Retry, which then shows the replaced screen without connecting
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
