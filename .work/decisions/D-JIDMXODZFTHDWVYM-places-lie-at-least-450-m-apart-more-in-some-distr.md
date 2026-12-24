---
status: accepted
importance: structural
date: 2026-12-24
read_if:
  - you change how far apart places lie, or how many there are
  - you add a kind of building, or decide what one is worth
refs:
  - core/src/world/worldgen.rs#plot_building
  - content/packs/mork.deadvox.site-generation.ts
---

# D-JIDMXODZFTHDWVYM Places lie at least 450 m apart, more in some districts than in others, and a few plain buildings stand alone

## Context
With places evenly strewn, the way to the next one is much the same everywhere. The sheet map-design offered three distances, and buildings alone in the country from none to as many as today.

## Decision
The owner, 2026-12-23 (sheet map-design):
- distance, picking no option: "i think it'd be most interesting with having a wider span, so e.g. between 450-1350 m".
- houses = few: "the calibration to consider is _what_ types of POIs are they? Eg. a simple little cattle shack in the middle of nowhere gives a nice feeling of breaking the monotony while still not being especially valuable".

What follows from it:
- No two places with something in them lie nearer than 450 m to each other. Each district has a spacing of its own, and two of them need the greater of their two. Where they lie closer, content's rank says which one stays; the other becomes an empty crossroads. A crossroads keeps no distance, and it is never dropped, since the roads' graph needs one place in every square.
- Lone buildings are kinds of their own in content, simple and of little worth. They are not small places.

## Why
One least distance for all keeps places apart and leaves the ways alike. Spacings by district make some country crowded and some empty. The greater of the two is a rule that both places work out alike from their neighbours.

## Consequences
- The lower end of the span is a rule and its upper end a tendency: a few places have their next one farther off.
- The numbers are a first calibration, and content's to change. The spread is centred on what the owner asked for and is hardly wider than before. A wider range of spacings with more places came closer to "wider", and just missed two of the bounds set for the sketch. Whoever tunes the numbers starts there.
- What a kind of building is worth names a loot table on the server's side only, since a client works out the layout for itself (D-FM5HROUS7T3JWQNK).
