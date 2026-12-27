---
phase: initialize
parent: U-HLJBDN6AJI7YF3GW
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - 'Every spot of every plan that content draws over can be reached and left on foot, in every layout and stretch, and
    a drawing with a fault is refused at load by plan, layout and key'
  - 'A room that content draws can be left only through its doors, or is refused by name'
  - 'The houses content names are the same ones after a restart, on every platform, and in whichever order squares are
    built'
  - 'A world without a named house does not start, and says which place lacks what; a hand tool prints seeds that have
    the district, and the hours between its places'
  - 'From every spot to every other there is a way with its length, over several roads and up to a bed. A person watched
    and one unseen arrive on the same moment, and thirty days unseen ask for no square'
  - 'A save from before a spot was moved, renamed or taken away is refused, and one from before its hours were changed
    is not'
  - 'The start with the first game''s district takes no more than 2 s on the reference machine'
---

# slice/spots

## Purpose
Beds, counters and boards stand in houses that the generator has put up, content's rules name them by a key, and persons
walk to them from anywhere in the district.

## Scope
In: spots, things and rooms drawn over a plan in the server's own content; places and houses found from the seed; the
net of ways from spot to spot, over roads; the table of next ways; what the save keeps of it.
Out: locks on rooms and who may enter (slice/away); doors that shut (slice/doors); paths one can see and yards
(slice/buildings); ways barred for some; the drawings for the game's own houses, which wait for the owner's plans.

## Context & constraints
- Agreed with the lead of slice/buildings (2026-12-27): nothing of this enters the plans' format, and the way from a
  front to the road is this slice's. Doors get leaves and porches posts, so a search asks for a block's shape. Rooms,
  stairs and exits of the five plans aren't settled.
- The roads come from the map, as lines (the lead of the ground, 2026-12-26).
- Nothing is compiled for this milestone until milestone/horde is finished.
- The plans aren't on main yet, nor is the new ground's walk for persons (one-day's persons-on-facets).

## Next
Designed and reviewed (2026-12-27): seven findings, all taken. Six were verified closed, the last was a wording. Built
once milestone/horde is finished, the plans are on main and one-day's persons walk on the new ground. DESIGN.md's tasks
come in their order; the first two need no persons.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
