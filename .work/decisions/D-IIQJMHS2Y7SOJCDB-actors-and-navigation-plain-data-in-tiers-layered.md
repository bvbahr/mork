---
status: accepted
date: 2026-12-04
read_if:
  - you add an actor kind, an AI behaviour or an activity tier
  - you touch pathfinding, flow fields, steering, bashing or hordes
  - you change what blocks or pieces can be broken
refs:
---

# D-IIQJMHS2Y7SOJCDB Actors and navigation: plain data in tiers, layered navigation, everything breakable

## Context
Skelly's zombies did no route-finding: they steered toward a goal and bashed an obstacle only when there was no local way past. Unloaded zombies became regional hordes. mork adds multiplayer, verticality (basements, storeys, mountains) and a target of hundreds of actors smooth on turd1.

## Decision
- Actors are plain data in fixed-capacity tables, one set of arrays per system, addressed by generational handles. A content kind selects mechanisms and their values.
- Activity tiers follow position only:
  - full near a player;
  - reduced and staggered further out in the interest volume;
  - abstract regional hordes outside every player's block of nine.
- Navigation has three layers:
  - local steering, collision, separation and bashing;
  - a walkability graph per chunk and body class, with regions and cross-chunk portals for hierarchical search;
  - one shared flow field per pursued player.
- Terrain and buildings are breakable by both enemies and players; bashing through is a costed edge.
- Enemies are very dumb: they wander, and use the shared flow field once they have noticed a player.
- Abstract hordes keep moving across the region graph whether or not any player is joined.

## Why
- Plain data and tiers keep hundreds of actors within budget and deterministic per build. Tiers that follow position, never load timing, are skelly's lesson.
- A shared flow field per target costs players × nearby cells rather than one search per zombie, which is what makes hundreds of pursuers affordable.
- Everything breakable means no base is permanently safe. That serves dread, and sieges emerge from bash costs.
- The world never pauses (D-SHEK7V45XSFBH4T5), and an empty server is no exception: players return to a world that has moved on.
- Dumb enemies are cheaper and scarier in numbers. A smarter stalker (GOAP or similar) is far-future work.
- Body abilities (climbing, jumping gaps, crawling, opening doors) are content-selected mechanisms. The initial set is small, but nothing rules any of them out later.

## Consequences
- Each body class adds one walkability graph per chunk, so classes are shared across kinds.
- Breakable terrain makes paths run through solid volume. Bash edges must be bounded (by depth or search radius) to keep flow fields surface-sparse; this is measured in the horde milestone.
- The region graph also carries sound propagation, with portals and closures attenuating noise.
- Navigation data is derived, server-only, and never networked or saved. Clients interpolate actors and never predict them.
