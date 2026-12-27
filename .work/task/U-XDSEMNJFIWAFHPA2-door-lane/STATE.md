---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - Inside a wall a hunter that goes to its place there is asked to move towards it whatever it faces and however the pack pushes, shown for all 65,536 facings
  - Hunters of a pack that wish askew through a door on sloping ground come through it, the review's pair among them
  - No move on level ground changes, and no more boxes of ground are judged
---

# task/door-lane

## Purpose
What a hunter is asked to do inside a door survives being put into whole steps of its input, so that no facing presses it against the jamb.

## Scope
In: how a move inside the wall, with the pack's push joined to it, becomes input parts
Out: where a hunter turns in, how long it holds a door, which boxes are judged (task/door-turn); the push outside of doors

## Context & constraints
- Cut out of task/door-turn (U-LVNX2CWZTO5SNY22) by the review's rule. The check of its one fix round closed two of three findings and left one medium open: a move inside the wall is rounded to the facing, read back and rounded again, and for 360 of 65,536 facings the second rounding takes the part across away or turns it round. It bears on a hunter within a millimetre or so of its place, beside another that pushes it.
- The branch stands on task/door-turn. The two go into task/building-plans together, once this has a review of its own.

## Next
Being built on task/door-lane, by the brief `briefs/door-lane.md` on the shelf. Then its review.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
