# Survey: laying out country and roads without a whole map

The test for each method is ours, not its author's. A chunk is generated alone from the seed and content, within a bound of work and memory fixed at load. The world has no end sideways. The result is the same bits on every platform. The ground is known only at nodes 2 m apart.

How each claim is known is marked: **[read]** the source itself, **[wiki]** a fan wiki or community reverse engineering, **[abstract]** only a search result's text or an abstract, **[ours]** our inference.

"Same bits" is never a property of the methods below. Each can be written in whole numbers with ties broken by a fixed key, and then it holds [ours]; where a method resists that, it is said.

## Country

### Climate noise: Minecraft since 1.18
- **Idea.** Several slow noise fields (temperature, humidity, continentalness, erosion, weirdness). Each biome is a box in that space, and a point takes the nearest one [[wiki](https://minecraft.fandom.com/wiki/Biome)]. The terrain's height comes from the same fields through splines, not from the biome [[notes on a talk, second hand](https://github.com/mebusy/notes/blob/master/dev_notes/minecraft_world_gen.md)].
- **A chunk needs** the noise at its own place. No neighbours.
- **Goes wrong.** Sizes and shares come out of the noise and are tuned, not set. Any two kinds that lie side by side in the space can meet, and only those.
- **Holds here: yes.** It is the base of the draft.

### Height from the biome, then blurred
- **Idea.** Each biome has its own height function, and borders are smoothed by averaging the biomes round a point. A normalised sparse convolution does it without square artefacts [[abstract](https://noiseposti.ng/posts/2021-03-13-Fast-Biome-Blending-Without-Squareness.html)].
- **A chunk needs** the biome at many points round it.
- **Goes wrong.** The cost grows with the width of the border, and wide borders are what a car needs [ours].
- **Holds here: yes, but dear.** Blending by nearness in the slow fields gives a continuous ground with no search [ours].

### Rings round a centre: Valheim
- **Idea.** An ordered list of rules on the distance from the middle and a noise. The first that matches is the biome [[community reverse engineering](https://metabot.gg/en/valheim/map)].
- **A chunk needs** its own place only.
- **Goes wrong.** It needs a centre and an edge. Far out, everything is the last ring.
- **Holds here: only near the start.** The draft keeps one idea of it: the slow fields are pulled toward gentle country round the start.

### A whole map first: Dwarf Fortress, 7 Days to Die, Project Zomboid
- **Idea.** Dwarf Fortress seeds fields on a grid, fills them fractally, rejects worlds it cannot repair, then runs erosion and rivers [[read](https://www.gamedeveloper.com/design/q-a-dissecting-the-development-of-i-dwarf-fortress-i-with-creator-tarn-adams)]. 7 Days to Die builds a map of fixed size from a seed before play [[wiki](https://wiki.7d2d.net/guides/advanced-rwg-configuration.html)]. Project Zomboid's towns are made by hand, and its generator fills wilderness only [[abstract](https://projectzomboid.com/blog/news/2023/12/zleigh-ride/)].
- **A chunk needs** the whole map.
- **Holds here: no.** The world has no end. What is lost with it is real rivers and erosion, which look far. This is why the draft has no rivers.

## Places

### One attempt a cell: Minecraft's structures
- **Idea.** The world is cut into cells. Each holds one drawn spot, kept off the cell's far edges by a separation [[wiki](https://minecraft.wiki/w/Structure_set)].
- **A chunk needs** the cells within the structure's reach.
- **Goes wrong.** The grid shows if the spot has little room to move.
- **Holds here: yes.** The draft uses it for every place.

## Roads

### Overmap by overmap: Cataclysm DDA
- **Idea.** Country is made in overmaps of 180 by 180 tiles. Each one continues the roads of the neighbours that exist already, then joins its own cities [[docs, read](https://docs.cataclysmdda.org/JSON/OVERMAP.html); [`overmap.cpp`, read](https://github.com/CleverRaven/Cataclysm-DDA/blob/master/src/overmap.cpp)].
- **A chunk needs** its overmap and the record of what was visited before.
- **Goes wrong.** The same seed gives other roads when the overmaps are visited in another order: exits are copied only from neighbours that exist, and drawn at random toward those that do not [read].
- **Holds here: no.** Our server and client must agree with no history. Drawing each border's exits from the border's own hash would repair it [ours]. But then roads bend to meet exits that lead nowhere in particular.

### A graph over jittered points
- **Idea.** One point a cell, joined by a graph that is decided locally. The relative neighbourhood graph joins two points when no third is nearer to both than they are to each other. It holds the least spanning tree, so everything is joined, and it is planar [[abstract](http://jeff.cs.mcgill.ca/~godfried/teaching/mir-reading-assignments/RNG.pdf), [reference](https://mathworld.wolfram.com/RelativeNeighborhoodGraph.html)]. A Rust port of LayerProcGen uses it for endless roads between towns [[read](https://github.com/oli-obk/layer-proc-gen)].
- **A chunk needs** the cells within a proven distance: three here.
- **Goes wrong.** The graph is blind to the land, so a link can cross a mountain. It has few loops.
- **Holds here: yes.** The draft uses it. Voronoi edges and Delaunay are also local. But a Delaunay graph has about twice the roads and sharp angles between them, and Voronoi edges run between places instead of to them [ours].

### Layers with declared reach: LayerProcGen
- **Idea.** Each layer is computed in its own chunks and may read lower layers within a declared margin [[read](https://runevision.github.io/LayerProcGen/md_PlanningAtScale.html)].
- **A chunk needs** the layers under it, each within its margin.
- **Goes wrong.** Margins add up through the layers, so a deep stack is dear when nothing is cached.
- **Holds here: yes.** It is how the draft's bound is counted: places, then links, then main roads, then ways.

### The cheapest way over the land: Galin and others
- **Idea.** An anisotropic least-cost path whose cost weighs slope, bend, water and crossings, and is infinite above a limit [[Galin et al. 2010, read](https://perso.liris.cnrs.fr/egalin/Articles/2010-roads.pdf)]. Networks are built in levels, great roads first [[abstract](https://www.semanticscholar.org/paper/Authoring-Hierarchical-Road-Networks-Galin-Peytavie/7c9454fc5d9689f84dce7444383c9c5678494559)].
- **A chunk needs** the whole search region of every road that may touch it.
- **Goes wrong.** Cost: they report 0.11 s on a 60 by 60 grid, and 1.75 s with bends counted over 12 headings. Floating-point costs also break ties differently on different platforms [ours].
- **Holds here: yes, once bounded.** The draft searches stage by stage inside a narrow corridor round the link, in whole numbers. Hairpins are lost with it.

### Tensor fields
- **Idea.** Streets are traced along the directions of a tensor field, which gives city grids and rings [[Chen et al. 2008, abstract](https://www.sci.utah.edu/~chengu/street_sig08/street_sig08.pdf)].
- **A chunk needs** every trace that may pass it, from its start, and the traces before it that stop it.
- **Holds here: no** for country roads. It is a candidate for the streets inside one bounded town.

## What deadvox did
Read in its source, `packages/deadvox` at 532256bb6.
- Its region map (kinds of country, a road graph, settlements) was **planned and never built**. Its CHALLENGES.md asks for the same thing as we do: region and settlement layers as inputs above the chunk, and lots that own their ground and blend at their edges.
- What it has is one bounded composed site. `engine/src/core/composeRoads.ts` runs a least-cost search over a coarse grid of the shaped land, with 16 headings and a steepest grade per kind of road. It then pulls the track tight and joins each new road to the network laid so far.
- **Holds here:** grade limits per kind of road, and roads as shapes over a pure function of a column. **Does not hold:** joining to "the network so far", because it depends on order.

## What the survey leaves
| | Method | Why |
|---|---|---|
| Keep | Slow fields with kinds placed in them | No neighbours, no centre, natural order between kinds |
| Keep | One drawn spot a cell, joined by the relative neighbourhood graph | Joined everywhere, decided within three cells |
| Keep | A least-cost way, bounded to a corridor | The only method here that looks at the slope |
| Out | A whole map, and rivers or erosion with it | The world has no end |
| Out | Growing from what exists | Depends on the order of visits |
| Out | Rings | Need a centre |
| Out | Tensor fields | Traces have no bound |
