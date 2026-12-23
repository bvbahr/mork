---
phase: initialize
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


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Not started. First a survey: how other games lay out country and roads without a whole map, what deadvox did, and which of it holds under the constraints. Then a draft the reviewer reads, and maps drawn from it for the sheet.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
