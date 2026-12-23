---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you change how a zombie moves toward a player
  - you add an enemy that finds routes
  - you plan bashing, regions or drops for zombies
refs:
---

# D-4CAVBY52XNUR55NB The horde's zombie does not route: it walks straight at what has its attention

## Context
Amends D-ZCXI4AUT53R6AEKI, which gave every hunter a walkability graph and flow fields, and D-3SOHCVQ423MB7P2D, which put bashing in survival-loop. The owner, 2026-12-23, asked whether routes should go down cliffs (sheet drive-calls/2026-12-23-over-the-edge-2): "wait; i don't think zombies should route at all - here might come other enemies that do, at some point, but the bulk zombie that comes in hordes do not route - they should just walk straight towards whatever has their attention, and if they're blocked, then they slide off the blocking feature, and will try to bash their way through".

## Decision
The zombie that comes in hordes finds no routes. It walks straight at what has its attention, slides off what blocks it and tries to bash through. Another enemy may route.

## Why
It is how the owner wants the horde to feel. The prototypes point the same way on cost: neither regions nor drops brought anything that could be seen, and no wall made the server rebuild a route in use.

## Consequences
- Drops in routes, regions and route rebuilds are not built for this zombie.
- Until zombies can damage blocks, a closed wall stops them.
- The order (owner, 2026-12-23, sheet drive-calls/2026-12-23-straight-zombies, before-bashing = straight-then-bash): straight walking in slice/tiers, and bashing right after that slice, so block damage moves forward out of survival-loop.
- The route finding stays, chosen for each kind of enemy in content and off for this zombie (route-code = keep-off). Its tests keep running, and it is checked that it costs nothing while no enemy uses it.
- The horde milestone's second criterion says this instead of routes (goal = yes, in the sheet's words).
