---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you touch pathfinding, flow fields, steering, bashing or sound propagation
  - you add a body ability or body class
refs:
  - server/src/nav.rs
  - server/src/nav/graph.rs
  - server/src/nav/field.rs
  - core/src/movement.rs#Collider
---

# D-ZCXI4AUT53R6AEKI Navigation is layered: steering, a walkability graph per chunk, and flow fields per remembered goal place

## Context
Skelly's zombies did no route-finding: they steered toward a goal and bashed an obstacle only when there was no local way past. mork adds verticality, so local steering alone is not enough.

Amended by D-4CAVBY52XNUR55NB (owner, 2026-12-23): the horde's zombie uses steering alone. The graph and the fields are for kinds whose content chooses routes.

## Decision
- Navigation has three layers:
  - local steering, collision, separation and bashing;
  - a walkability graph per chunk and body class, with regions and cross-chunk portals for hierarchical search;
  - flow fields per remembered goal place and body class, shared by every pursuer of that goal, from a bounded pool
    of slots per class sized at freeze. A pursuer routes only to where it last saw or heard a player, never to an
    unseen player's position (the owner, 2026-12-16, drive-calls/2026-12-16-flow, unseen-pursuit = last-seen; amended
    from one field per pursued player). A field is built backwards from a snapshot of its goal in a build slab, under
    a per-tick work budget shared with graph builds, and adopted by the pursuers that wanted that goal when it
    completes, so a moving goal never restarts a build in flight. A build stops once its followers have a route, so a
    placed field need not cover its box: it answers only for the cells it settled, and a follower it leaves out marks
    the goal to be asked for again (slice/tiers, f6035526).
- Bashing blocks until they are destroyed is a costed edge, bounded by depth or search radius (D-3SOHCVQ423MB7P2D).
- The region graph also carries sound propagation, with portals and closures attenuating noise. This is later work: the
  first hearing (slice/flow, U-XFKJDTOISW6S4YUI) is a straight-line radius read through one rule that this replaces.
- Navigation data is derived and server-only; it is never networked or saved. Clients ease remote actors toward the server's word, carry them on at the velocity it told until the next is due (D-HKFKA4OYWIGSJOTG), or place them where it says (D-KCYC5KS6ADOPLJ67). They never predict what one will do.

## Why
- A flow field shared by every pursuer of one goal costs distinct requested goals × nearby cells, rather than one search per zombie, which is what makes hundreds of pursuers affordable. The pool's slots bound the fields resident at once, and the per-tick work budget bounds the work over time: graph and search steps are paid before they run, while a look for a build's followers runs whole and is repaid from later turns, so a single tick can do more than its budget; neither bounds the distinct goals requested over time, so more goals than slots take turns and rebuild.
- The graph asks movement's own box (`Collider`) what a body can stand on and pass, and never keeps a copy of its rules,
  so an edge the graph admits is a move `movement::step` makes: it may miss a route and never invents one.
- Body abilities (climbing, jumping gaps, crawling, opening doors) are content-selected mechanisms. The initial set is small, but nothing rules any of them out later.

## Consequences
- Each body class adds one walkability graph per chunk, so classes are shared across kinds.
- Breakable terrain means a route can require destroying a blocking solid before traversal. Bash edges must be bounded to keep flow fields surface-sparse; this is measured with a kind that both routes and bashes (D-3SOHCVQ423MB7P2D).
