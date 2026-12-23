---
phase: execute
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
A coder works on task/replaced-while-joining; then its review, and the merge after slow-join.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
