---
status: accepted
importance: structural
date: 2026-12-24
read_if:
  - you change what roads join, how steep they are, or what they do where the land is too steep
  - you change or add a tunnel, or put something beside or over one
  - you read the ground's height at a place, as if there were only one
refs:
  - core/src/world/worldgen.rs#surface_height
  - core/src/world/worldgen/reader.rs#PointReader
  - core/src/world/map/tunnel.rs#covers_mode
---

# D-JAL54OMCQ5UU347O Asphalt joins neighbouring towns, and a road goes through a hill where its cut would be too deep

## Context
Roads are made pleasant to drive (D-NX5OKNFBX6N4WQQT), so each kind has a steepest slope, and steep land has to give way to it or stop it. The sheet map-design asked what asphalt joins, and what a road does where the land is too steep.

## Decision
The owner, 2026-12-23 (sheet map-design):
- asphalt = towns: asphalt joins neighbouring towns. Gravel joins villages and dirt the rest, which is ours.
- steep, picking no option: "tunneling would be cool". And on rough: "it'd be really cool if we could design for (road)tunnels too".

What follows from it:
- A road cuts and fills up to a limit. Where the cut would be deeper it goes through the hill, whatever its kind. Where that will not do either it becomes a lesser kind of road, and where none holds there is no road.
- A tunnel is cut from the depth field itself, with whole rock over and beside it in the ground as it ends up. It is refused where that does not hold.
- That rock is asked for as a whole layer of the ground's cells round the room, from a little behind each mouth on, and not as a thickness. The heights at the lattice's nodes prove it.
- A tunnel is alone in its rock. No other link's corridor and no place's reserve may reach it, and every link near by is checked for that.

## Why
A tunnel keeps a slope that a deeper cut would also keep, without the scar. It has to be judged on the final ground, since roads and places change the land over it. Corridors and reserves follow from the places alone, so every chunk finds the same tunnel and needs no neighbour's finished road. That is worth the few roads it costs.

A thickness failed as measured from the room's outline. The depth is nought there by its own formula, so rounding, or a bend drawn straight across a cell, leaves a thin film of air on the wrong side, and how thick it can get is seen and not bounded. Whole cells of rock need no such bound, and the ground is linear between the nodes, so nothing between them has to be looked at.

## Consequences
- A main road is a wish and not a promise. Some break off, mostly where the land falls away and a bridge is wanted.
- Every reader of the ground asks it with a height, since there may be air under rock.
- That links which share a place keep their corridors apart is not proven, so the check may not be left out for them.
- Tunnels are bare rock at first, with room for a lining of blocks.
- The owner's rule that asphalt eases into slopes (sheet ramps, 2026-12-15) is held by how a road is shaped, and judged by how it shakes a car. So far only a model of one has been over it.
