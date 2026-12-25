---
status: accepted
importance: structural
date: 2026-12-25
read_if:
  - you change how a hunter without routes passes a door, or what it remembers of one
  - you change what a pack does at a door or beside a wall
refs:
  - server/src/spacing/door.rs#to_a_door
  - server/src/spacing/door.rs#DoorStep
---

# D-DWQJH3EAM7R2VTTS A hunter without routes steps sideways to a one-lane door beside it, and to no door twice

## Context
The horde's zombie finds no routes (D-4CAVBY52XNUR55NB), so nothing tells it that a door is where it goes. Relaxing the push at a door, as a hunter with a route has it (D-RKBGQLEFAYO4LGIZ), let a pack through too slowly: a hunter that wishes straight at its goal wishes less and less sideways as it nears the door's line. And whoever came last, with nobody behind it to push, stayed at the wall right beside the door.

## Decision
A hunter that a wall stops beside a one-lane door it fits steps sideways to that door and goes through, whether its pack pushes it or not. It holds on to the door until it is through the wall, and it steps to no door twice while its goal stays near. This is the one exception to walking straight.

## Why
- The owner chose the step over a slow door and over a pack that stays outside (sheet drive-calls/2026-12-24-door, pack-at-a-door = step-to-it), wanted the last one, whom nobody pushes, to step too (drive-calls/2026-12-25-door-play, last-one-at-the-wall = step-too), and approved how it looks when played (2026-12-25).
- It needs a memory. A rule told by the moment alone, by the wish or by the push, undoes its own step wherever two walls with a door each meet: each door lies back through the other, and hunters went round the corner for ever.
- It errs towards standing, because a hunter that stands is one that will bash.

## Consequences
- It looks no farther than the wall it stands at. A door further off than its reach along the wall is not found, and that stays so: seeking a way is what a kind with routes is for.
- A door shut and opened again in front of a hunter in the middle of its step does not draw that hunter again while its goal stays where it was.
- A player who keeps running to and fro behind such a corner can keep hunters going round for as long as they run.
- That the steps come to an end follows from the rule; that a pack then settles is measured, not proved.
