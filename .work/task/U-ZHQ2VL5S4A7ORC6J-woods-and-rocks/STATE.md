---
phase: execute
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - A reviewed design says by what rule trees, bushes and rocks stand in each kind of country from the seed alone, what they stop and hide, what a player can do to them, and what they cost client and server
  - Pictures from the map trial show every kind of country dressed by that rule, on foot and from a road, near and far, by day and by night, and the owner has said what they think of them
  - What the generator and the drawing have to build is written down as work of its own
awaiting: owner
awaiting_since: 2026-12-25
---

# task/woods-and-rocks

## Purpose
Give the new map its trees, bushes and rocks: without them a correct hill looks empty, and "wooded hills" is so far only a name. They have to be settled before the generator is built, since a world that gets them later starts anew.

## Scope
In:
- where they stand: by country, slope and nearness to roads and places
- what they are in play: for a body, a zombie, a car, a shot, a zombie's sight and a player who wants wood
- how they are drawn from near to the end of the view, within the frame's budgets
- a trial on the map walk's client for the owner's eyes, never merged

Out:
- the relief itself: designed in slice/faceted-ground's DESIGN-map.md, and built with its generator
- the building of what is designed here: it goes with that generator, so that worlds start anew once
- grass and small growth without a body: milestone/own-art's look of the ground
- what wood or stone is worth, and tools for it: milestone/survival-loop

## Context & constraints
- The owner, 2026-12-23: gentle ground with steep regions to find (D-EMEOATUI2UBTABFN); faceted shapes, toned down (D-CY5FH4CY3BX7P2ZV); country, places and roads by the seed (D-TE7AWNQDQ62GY3AB).
- The owner has seen no picture of the mix. Pictures come before the build.
- Terrain has 4 % to spare at the shipped view (B-4DRR7ZRHKC6N355G), and the new light wants that room too. So what woods cost has to be paid from somewhere that is named.
- A zombie walks straight at what has its attention and finds no way round (D-4CAVBY52XNUR55NB).
- The map walk is with the owner now (task/map-walk). Its branch and what they run from it stay as they are.

## Next
Hold: The owner walks the trial and answers five questions: sheet woods-and-rocks/woods-and-rocks.ask.json on the shelf

DESIGN.md is written and reviewed. What the last check left open is settled in its text by the lead: the rule to the bit is a program on the shelf, and the points on obstacles are carried whole to a design of their own.

1. DESIGN.md takes the trial's second round, with what the owner says:
   - crags and mountains with lists of trees and rocks of their own, and the table's new numbers, counted by the design's own procedure
   - rocks thick where it is steep and few elsewhere: in the trial's crags they lie nearly everywhere, which section 6 names as a failure
   - rocks that do not spill into the next country: the blended numbers give the hills three times the rocks they had
   - crowns are not raised on slopes, unless the pictures the owner approved need it: it buys too little (Evidence)
2. The obstacles' design as work of its own, shown to the horde's lead before anything is built.

## Evidence
- The trial: `trial/woods` at 0435ea392, from `task/map-walk`, never merged. `client/look/play.sh woods list` names its places. Pictures and two films: `woods-and-rocks/` on the shelf.
- Its plants are the shelf's rule: a reviewer compared the program with `rule.rs.txt` step by step (`woods-and-rocks/sheet-review.md`). Checked over its ground: no two plants too near each other, none on a road's tread, in a place or in a wall.
- Boughs alone hide a person wholly, of about 2,600 pairs a cell in hill woods: at 40 m 15, 29 and 47 on slopes of 10, 18 and 25 degrees, at 12 m at most 6. With the crowns raised on slopes 10, 17 and 26 at 40 m, and as many as before at 12 m. The bound set beforehand, half as many at 25 m, was missed: 17 % fewer.
- Crags, mountains, hills and gullies were told apart 8 times of 8 by the one who made them, and by the sheet's reviewer. In the first round crags, mountains and hills could not be.
- Not measured: what the plants cost to draw. The thickest view has 82,698 triangles of them.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: plants come from the seed and are not stored; a world keeps only which of them are gone
- [ ] learning: a crowd that walks straight sticks on square trunks and flows past round ones
