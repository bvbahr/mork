---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you change what natural ground is made of, or what a face or facet of it is drawn as
  - you want the colour of the ground to tell where one can walk
  - you add a kind of country or give one its own ground
refs:
  - core/src/world/ground.rs#ColumnSampler
---

# D-A5UPBR5U7245ETQY A block looks like what it is, steepness never decides what it is, and a country names what its ground is made of

## Context
On the new ground, natural ground steeper than 50 degrees was generated as rock (987c72732), so that one could see where one can walk. The owner played it and was asked on the sheet new-looks (2026-12-26). The generator knows one top material, grass, for all five kinds of country.

## Decision
The owner, 2026-12-26:
- "the block should be what it _is_, so if it is grass, then it looks like grass - if it _is_ rock, then it looks like rock".
- "i didn't say that steep ground should be grass, though / i said that blocks should be the material that they are, no matter it steepness".
- Asked whether crags and mountains should have real rock as their ground, flat or steep: "yes".

So:
- What is drawn of natural ground is always the material of the block that is there, near and far. A sliver shows the block that owns it.
- Steepness never decides what a block is. Its layer does: the top material over the whole skin of the ground, then the one under it, then rock.
- What the layers are made of belongs to the country and stands in content. A country that names nothing has the world's own.

## Why
A player digs, builds with and reads the ground by its look, so a look that isn't the block misleads. Rock where a place is rocky says something about the place; rock where a cell happens to be steep came out in 2 m steps, with single cells standing alone.

## Consequences
- The ground's colour does not tell where one can walk. The limit of 50 degrees (D-BBQJOQ6UQIO44Q34) stands and is not shown.
- Steep ground in a grassy country is grass, because that is that country's top material and for no other reason.
- Crags and mountains are dug as rock from the first block, and their woods, farms and villages stand on it. The owner sees pictures before it goes in.
- Each change of a country's ground changes the world, so the generator's version goes up.
