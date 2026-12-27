---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - On ground of the new kind that slopes along a wall, a hunter turns into a door where its body has room, and comes through wherever an opening lets it through, also when the pack pushes it sideways before the wall or inside the opening
  - The most boxes of ground a hunter that holds a door has judged in a tick is stated, and a test counts it
  - On the old ground and on level ground no choice of a door changes, and a siege on the new ground judges doors at no more than a tenth more sweeps a tick than the 1335 of 4ac556e4e
---

# task/door-turn

## Purpose
Where a hunter turns into a door is chosen by where its body has room, not by the opening's nearest end alone, so that none stays outside a door it could take on sloping ground.

## Scope
In:
- where along an opening a hunter turns in, on faceted ground, and what it does before the wall until it stands there
- how long a hunter keeps its hold of a door when it is pushed sideways, before the wall and inside the opening
Out:
- the box a door is judged by (task/door-fit); which door is picked

## Context & constraints
- Split off from task/door-fit (U-IYTGNY2ZPXDUCBMY) by the review's rule. Its second step was reviewed, had its one fix round, and the check of that round closed the four earlier findings and found one new medium: the room a body needs is also asked for as far as its sideways speed is thought to carry it. That is reckoned too far, and it is asked inside the wall too, where a hunter can only go on. The scope here is wider than that step's: pushes by the pack count as well.
- The branch task/door-turn starts from that step (7a42e956f). It goes into task/building-plans after task/door-fit and the hunters.
- The rules of doors: D-DWQJH3EAM7R2VTTS.

## Next
Built and reviewed, and stopped by the review's rule with one medium finding open, which is now task/door-lane. It goes into task/building-plans together with that one and not before: until then a hunter pushed by another can stay pressed against a jamb.

## Evidence
- 7a42e956f, 2026-12-27, before the last finding is mended: 2405 tests of core and server. Of 2176 walls and lintels on ground sloping along the wall, and 1088 with a recessed lintel, no hunter stays outside; it turns back at most once and takes at most 23 ticks more. At most 37 boxes are judged by one that holds a door and 35 by one that seeks (31 and 20 met). Level ground is the same over 404 670 choices. The siege's six counts are unchanged, 1028 sweeps for doors a tick (at most 1470). The reviews: `briefs/door-fit-turn-review-astra.md` and `door-fit-turn-fixes-review-astra.md` on the shelf.
- f6c2c98dc, 2026-12-27: 2414 tests of core and server. The sweeps of 2176, 1088 and 2416 cases hold, and 176 of two and three hunters ticked together all come through, at least 0.69 m apart 30 ticks after. At most 37 boxes are judged by one that holds a door before the wall and 35 by one that seeks; in the wall 43 and 41, and 6 more under a push across (31 and 20 met). Level ground gives the same moves over 404 670 calls. The siege's six counts are unchanged, 1029.7 sweeps for doors a tick. The review found two medium and one low, the check of the fixes closed all but the pack's push (`briefs/door-turn-review-astra.md`, `door-turn-check-astra.md` on the shelf).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
