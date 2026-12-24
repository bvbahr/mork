---
status: accepted
importance: structural
date: 2026-12-24
read_if:
  - you write or change a terrain generator, or what its content says
  - you add a kind of country, place or road, or let a mod or another game lay out its world
  - you want more than one place in a square, or a road that finds its way over open land
refs:
  - core/src/content/worldgen.rs#WorldgenContent
  - core/src/world/worldgen.rs#MorkShape
---

# D-TE7AWNQDQ62GY3AB A world is laid out from its seed as countries, places and roads, and content names them

## Context
Natural ground's roughness follows from its place (D-NX5OKNFBX6N4WQQT), so something has to say what each place is. The world has no end sideways, a chunk is generated alone, and every platform has to get the same ground (D-276Z5EFVMZJ73CIW). So no part of the map may need the whole of it.

## Decision
A world is laid out from its seed and its content alone, as kinds of country, places, and roads between the places.
- Country follows from two slow fields. The ground's numbers are blended by them, so one kind passes into the next without a border.
- Each square of a fixed grid holds one place. Places are joined by a graph that each of them can work out from its neighbours.
- Content names the countries, places, roads and lone buildings, with their numbers, how far apart places lie, how long a tunnel may be, and what steepness and bends cost a road that is sought. Nothing follows from the order in which it names them.
- The generator keeps the grid, the corridor a road is sought in, how it is sought, and a tunnel's room and cover.

The owner, 2026-12-23 (sheet map-design, rough = third): about a third of the land is rough.

## Why
A grid with one place in each square looks a little more even than points strewn freely, but it bounds how far a link reaches and how many roads meet in a square. A road that belongs to its two places, and to nothing else, is the same from whichever chunk one asks. What the generator keeps is what those bounds, or a clean tunnel on the lattice, rest on. The rest is a designer's or a modder's to tune (D-QM2KRIGLVLWDQP7E).

Weighed against it: country as cells, where any kind may meet any other and a smooth border costs a search; and roads sought over open land, which no small bound holds.

## Consequences
- Two places in a square, or places nearer to its edge, break the bounds. They are not a matter of content.
- Content outside the ranges that the bounds need is refused at load.
- A game without places has no roads, and nothing to wait for. The core knows countries, places and roads, and no game's words for them.
- Content's one block of numbers for buildings becomes kinds that stand at places.
- A road is sought in a corridor, so there are no hairpins: a mountain is gone round, through, or not crossed.
