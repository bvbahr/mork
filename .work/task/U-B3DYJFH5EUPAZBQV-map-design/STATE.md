---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'The owner has chosen, from a reviewed sheet that shows it, how a world is laid out: which kinds of country there are and how rough each is, how one passes into the next, and which roads there are and where they run'
  - A decision says what of that content names and what the generator works out, the same on every platform
  - What the layout asks of the ground's depth field stands in slice/faceted-ground before its generator is built
---

# task/map-design

## Purpose
How mork's maps are built, seen from far above: kinds of country, and roads through them, so that the ground's roughness follows from the place.

## Scope
In:
- the kinds of country (biomes, or what else is as large): their relief and roughness, how large they are, and how one passes into the next
- roads: which kinds there are (the owner names asphalt, dirt and gravel), how they find their way, what they do to the ground they cross, and what they lead to
- how much of it content says, so that a mod or another game lays out its own world
- pictures of whole maps from above and of the ground at eye height, for the owner to choose from
Out:
- building it: the generator is slice/faceted-ground's, and trees and rocks are B-UGR26USZB5YPWLKA
- what one finds in a place, and its odds (milestone/survival-loop)
- how biomes look, beyond their ground (milestone/own-art)

## Context & constraints
- The owner asked for it on 2026-12-23, on the sheet rough-ground (D-NX5OKNFBX6N4WQQT). The criteria are our reading of those words, and go to the owner with the first sheet.
- The default world is gentle where one lives, with steep regions to find (D-EMEOATUI2UBTABFN).
- The ground is a depth at the nodes of a 2 m lattice, linear between them (D-BBQJOQ6UQIO44Q34). So a road is a stretch where the depth itself is smooth, and one narrower than a few nodes cannot be drawn sharply.
- Worldgen is bit-exact on every platform (D-276Z5EFVMZJ73CIW), its shape numbers are content (D-QM2KRIGLVLWDQP7E), and a chunk is generated alone. So a road that runs for kilometres has to be known from the seed at any one chunk, within a bound of work.
- The world has no end sideways (D-NSOU4ADVCOQXUYOB), so nothing may need the whole map.
- What each roughness does to a car is measured: slice/faceted-ground's Evidence. One hill, one car.
- It can go on beside the body's box, and has to be done before the faceted ground's generator is built.
- The owner's answers of 2026-12-23, on the sheet `map-design/map-design.ask.json`. They were given on the version before its last corrections, and stand:
  - *distance*: "i think it'd be most interesting with having a wider span, so e.g. between 450-1350 m"
  - *houses*: a few alone in the country. "the calibration to consider is _what_ types of POIs are they? Eg. a simple little cattle shack in the middle of nowhere gives a nice feeling of breaking the monotony while still not being especially valuable"
  - *rough*: about a third. "it'd be really cool if we could design for (road)tunnels too - and especially thinking about subterranean POIs"
  - *steep*: "tunneling would be cool"
  - *asphalt*: neighbouring towns
  - *refuge*: yes, "that is, no special code needed for this". We read it as: steep faces stay as the land makes them, and nothing is built to make or to prevent such a spot

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The owner has answered, and DESIGN.md says what each answer became. Its review is over: sound with findings, and the claims that went too far are narrowed. The records are entered, DESIGN.md is slice/faceted-ground's DESIGN-map.md, and this unit closes.

What we are least sure of:
- the work of the worst square has no complete bound. The estimate is about a second, over the pace of a third of a second. Testing the cover on the final ground did that. The square with the most work seen took 8.6 ms on the loaded build host
- whether the span is what the owner meant by "wider": it meets the bound, but its middle eight in ten are 624 m wide where they were 612, only farther out
- main roads still break off, 13 of 192 on fresh seeds, mostly where a bridge is wanted. Tunnels saved one of 14 there
- nothing of the engine has been in a tunnel

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: the owner has chosen, from a reviewed sheet. How the span, the tunnels and the lone buildings came out of it has pictures on the shelf, `map-design/second/`. The owner has had the link since 2026-12-23.
- Criterion 2: met by D-TE7AWNQDQ62GY3AB on how a world is laid out, with D-JIDMXODZFTHDWVYM on places and D-JAL54OMCQ5UU347O on roads.
- Criterion 3: met by slice/faceted-ground's DESIGN-map.md, "What the generator has to do", and points 3 and 4 of its PLAN.md.
- 2026-12-24, the sketch after the review of the owner's version, over 18 seeds tuned on and 6 fresh ones run once, against bounds written before. The span holds its bounds: 94 % of places have their next one 450 to 1350 m off, none nearer. The first draft had 93 % there, so what changed is that the short ways no longer outweigh the long ones. Every facet of the tunnels' floors and mouths is sound. Of the 96 main roads that lost 13, 6 break off. Failed: the cover measured from the room's outline, since 42 065 of 188 790 rays (12 152 of 50 169 fresh) start in a film of air there, 3 cm at most, with at least 5.7 m of unbroken rock behind it; main roads on the other seeds (53 of 480, and 13 of 192 fresh, over 1 in 16), one village shut off, and the bare slope limit on bends. The queue for squares held in a model, with mobs beside joiners. The time until a joiner stands on chunks held only where joiners get every chunk sent. DESIGN.md, "What the sketch showed", has the figures.
- 2026-12-24, the review of the version with the owner's answers: not sound, ten findings, none refuted. After the fixes: sound with findings, five claims too wide, narrowed since. The copies are `map-design/reviews/answers-review.md` and `answers-verify.md` on the shelf.
- 2026-12-23, a throwaway sketch of the draft, held against bounds written before each check's first run, over the 12 seeds it was tuned on and 6 it was not. Those 6 have been run twice since and are no longer unseen. After the verification the checks on roads, cuts, places' ground and banks were mended and run again on all 18. Every facet of every road is within its cross-fall and under 50°, and no road is cut by a lesser one. Sampled nodes agree at borders, corners and out to the world's end. Two bounds failed: facets on the inside of bends are steeper than the road's limit, by up to 1 % of slope, and one village is shut off by steep ground. This was the first draft's layout.
- 2026-12-23, the first review: not sound, 12 findings, none refuted. A copy is on the shelf, `map-design/reviews/draft-review.md`.
- 2026-12-23, the verification: sound with findings, the sheet ready with changes. None refuted.
- The programs, the bounds and the outputs that DESIGN.md quotes are on proto/map-layout at 415e706f, which is never merged. Older outputs and the maps are in `/scratch/agent1/mork/map-design/` only. No product code changed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
Where each item went when it was drafted: the eight decisions became six, with asphalt and tunnels in one, and lone buildings with the spacing. The learnings on cuts, seams and a check that stops at its bound became one. The learning on tunnels and slopes is no record of its own: it stands in DESIGN.md and in the item on bridges. The closer count of roads and the one store of roads are the generator's, so they and the open part of the perf item go into slice/faceted-ground's PLAN.md. A tunnel's lining and the enemies underground are part of the item on places under the ground.

- [x] decision: A world is laid out from the seed as kinds of country, places and roads. Content names the countries, places, roads, lone buildings, the spacing of places and the longest tunnel. The generator keeps the square, the corridor, the search and a tunnel's room and cover, since the bounds on links and roads rest on them, or a clean tunnel on a 2 m lattice does
- [x] decision: No place lies nearer than 450 m to the next, and districts differ in how much farther it is, so that most lie 450 to 1350 m apart (the owner's span). Two places need the greater of their two spacings between them, and content ranks which one stays. The numbers are a first calibration. There is still one place a square of 1024 m, since the bounds rest on that; two in a square or more play inside it would break them
- [x] decision: Asphalt joins neighbouring towns, gravel joins villages, dirt the rest (the owner's choice for asphalt)
- [x] decision: Where a road's cut would be deeper than 16 m it goes through in a tunnel of 12 to 250 m along the road, whatever its kind, with 4 m of unbroken rock over and beside it in the final ground. A tunnel is alone in its rock: no other road's corridor and no place's reserve reaches it. That is checked against every link near by, those that share a place included, so every chunk finds the same one without a neighbour's finished road. Within 64 m before a mouth the cut may be 24 m deep, or a mouth seldom fits on a slope. Where that will not do it becomes a lesser road, and then none
- [x] decision: Buildings stand at places, and a few alone, a little under 20 on a square kilometre. Lone ones are kinds of their own in content, sheds and shacks of little worth (the owner's wish), and their loot is named on the server's side only
- [x] decision: Faces too steep to walk up stay as the land makes them. Nothing is built to make or to prevent a safe spot there (the owner's choice)
- [x] decision: What lies under the ground belongs to the place above it or to the road it opens from. Each place has a reserve that never leaves its square, and caves and tunnels keep off it, so that mines and cellars can come later and nothing laid out moves. Only whose the ground is and what keeps off it is settled now
- [x] decision: A square of the layout follows the chunks' rule (D-EPAZAW7B2F6GAWUE): it is there a fixed number of ticks after it is handed to a worker, and the sim waits if it is late. Bodies ask for squares from farther off than they read, and a slot is held from the ask until nobody wants it. Squares are handed out at a fixed pace, and who is next is settled then: those a player wants now, the longest wanted first, and after them those only mobs want. A player's wait for squares is bounded; a mob's is not while players keep asking. When a joiner stands on chunks is bounded only if joiners get the chunks sent a tick, which the generator has to see to. The pace is not settled until the worst square is bounded and measured
- [x] learning: slow noise with too few bits of fraction leaves terraces in gentle ground. A map from above showed them; checks on slope and on agreement did not
- [x] learning: a limit checked at a search's own points says little of the ground that comes out. Road cuts were held there and not between, and the checks sampled a third of the roads, so all passed. Check every final facet
- [x] learning: comparing the steepest step at borders with the steepest elsewhere is a poor seam test, since one steep hill on a border fails it. Compare the same node as both sides make it
- [x] backlog: a proof of how many roads can touch a square that is closer than the planar graph's 141 (10 seen), or a bound on the rock one road may test. With 141 the estimated worst is over the pace. The way to go: no link spans three squares, so both ends would lie in 5 by 5 squares and 69 roads be the most. That is not proven for the sketch's filter, since a place lies 160 m off its square's edge and the box reaches 192 m. It needs a filter by the link's own line, or a proof for that margin
- [x] learning: a tunnel alone does little for roads on a slope: one side is too deep for a cut before the other has land enough for a mouth. What is left after tunnels breaks off where the land falls away
- [x] backlog: bridges or high banks for roads, where the land falls away: 45 of 80 links that still broke off failed there
- [x] learning: a check that stops measuring at its bound cannot tell a thick wall from none past it. Measure the thing itself, on the final ground
- [x] backlog: a tunnel's lining, lamps and portals, and whether tunnels under some 30 m are kept
- [x] backlog: places under the ground: mines, cellar systems, bunkers, and side chambers of road tunnels, in the reserves the layout keeps
- [x] backlog: enemies that find their way under the ground, since zombies walk straight and will not come into a mine
- [x] backlog: loot tables, and what each kind of building is worth. No loot exists today
- [x] backlog: one store of roads that squares share, since a table of whole squares is 91 MB and mostly empty
- [x] backlog: streets and junctions inside a town, where main roads now turn by up to 123°
- [x] backlog: measure the car on a smooth slope and at 20 m/s, since the roads' slope limits and speeds rest on neither
- [x] perf: done: the layout's noise and search steps counted, and timed in turns with today's generator on the build host. Not done: the reference machine, and any product code. Gap: the worst cold square is an estimate from noise counts and no bound, about a second on the build host with tunnels, where the pace allows a third
