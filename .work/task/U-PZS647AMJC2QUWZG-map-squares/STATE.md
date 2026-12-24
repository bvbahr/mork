---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - The work and the memory of any square of the map, for any seed and any content that loads, have a complete written bound, and a test counts that no square passes it
  - On the reference machine the worst square that can be built is worked out within the time the pace gives it, beside normal chunk generation; the pace and the wait are set from that
  - The same seed and content give the same square on every platform, in debug and release, out to the world's end, whichever square is asked for first, checked by hash
  - Countries, places, roads, tunnels and lone buildings follow content's keys, and content outside the ranges the bounds need is refused at load by name
  - Every tunnel's cover and floor hold on the final ground, against every link near by, and no road shapes a place that is not its own
---

# task/map-squares

## Purpose
The world's map, worked out from its seed: which country a place lies in, where places are, and the roads and tunnels between them. The rest of the generator waits for it, and its cost decides how long a player who joins waits for ground.

## Scope
In:
- a square of the map as a function of the seed, the content and the square's numbers: countries, places, links, roads, tunnels and lone buildings
- the depth of the natural ground at a node, from a square's list, since a tunnel's cover and floor are judged on it
- content's keys for all of that, and what is refused at load
- a complete bound of a square's work and memory, and the choices that make the worst square smaller
Out:
- chunks made from it, and anything drawn, walked or lit: slice/faceted-ground
- the sim's table of squares, who asks for them, and joining (slice/faceted-ground, DESIGN-map.md, "When a square is not ready"). What the pace has to be is settled here, and what to do about it there.
- streets in towns, bridges, and hollows other than tunnels

## Context & constraints
- The owner asked on 2026-12-24, in session, to drive "the map stuff in addition to the general looks". The slice's plan had nothing start before a body can move on facets. This part does not depend on how a body moves.
- DESIGN-map.md of slice/faceted-ground is what is built. Its rules came from the owner's answers (sheet map-design) and from a sketch, which is kept on proto/map-layout and never merged. The sketch says the rules most exactly, but it checks no content, picks kinds by their position, and overflowed far out in its first form.
- What is most likely wrong: the time of a square at the bound. Its work is bounded in DESIGN.md, and its time is only priced, roughly, from squares that do far less. For eight to join within the patience it has to fit into 100 ms on the reference machine, a third of what the pace allowed before.
- Bit-exact on every platform (D-276Z5EFVMZJ73CIW), nothing allocated after start (D-PSG42SGCEEZ762OS), and no game's word in the core (D-3POLEMZNRYHNLS6C).
- It stays on a branch of its own until the slice lands, after the first version of bashing. Main's own generator is not touched.
- The test suite's room on main is nearly used up, so the tests' time is counted from the start.

## Next
All six steps of PLAN.md are built, measured and reviewed. The pace is P = 2 and K = 6. The owner's walk over the map (2026-12-24, slice/faceted-ground, DESIGN-map.md on main) asks for more before this closes:

- **gentle bends** on every kind of road in flat country, which changes the rule that lays a road's way;
- **the wider spacing,** 450 to 1050 m and a third more places, with every figure taken anew on fresh seeds;
- **a worst square that fits.** The owner wants no wait for a slow square, so the second criterion stays as it is written. What is shown today is the worst that a search found, 24 ms; one at the bound is priced at 185 to 297 ms. The bound has to come down until even that one is there in time;
- floors on whole metres, and what plants need of a square's list.

One design for all of these comes first (shelf, briefs/looks-map-squares-bends-design.md), then its review and a new PLAN.md. The branch lands with the slice, after the first version of bashing.

## Evidence
- Bound: written in DESIGN.md, 251 000 lands, 19 800 bytes a list and 61 494 of scratch at most, every other kind of work capped beside them. The core's tests prove the partners, the 44 pairs that can shape a square and what a square's map asks for; and a test holds each row under its cap.
- Countries, places and links (`core/src/world/map/`): over 1000 places of each of seeds 5, 6 and 7, place, height, size and links equal the sketch's with content's odds and the link's own order.
- Same everywhere: hashes of the map near the start and at the world's end are pinned, and the Windows job runs them.
- Roads, main roads and ground: over 2873 links of seeds 1 to 3, way, heights, kind and main road equal the sketch's with tunnels off, as do the roads each square holds, and 10 800 nodes beside them equal its ground.
- Work seen with deadvox's content, over 13 448 squares of seeds 1 to 8, against the cap: places drawn 398 of 621, origins 232 of 388, windows 12 of 22, centres 12 of 43, lands on lanes 5499 of 42 300, under roads 4728 of 35 475, third places 43 613 of 148 992, search steps 56 816 of 549 900, main road work 32 132 of 84 304, heights held 3760 of 141 900, places settled 47 of 77. With tunnels: lands over walls 696 of 23 650 and under covers 5998 of 115 000, nodes shaped 5998 of 134 000 and looked at 6861 of 162 500, links looked through 24 814 of 1 655 500, link tests 19 756 of 1 111 550, reserve tests 5103 of 496 650, bores in a list 5. A list was then 9480 bytes and the builder 52 904; 493 of the squares hold a tunnel.
- Step 4 is reviewed, its fixes checked, and closed.
- Lone buildings: over seeds 1 to 3, 324 squares each, all 16 867 equal those of a copy of the sketch with the generator's draws and its level ground in 256ths. 63 plots differed until the copy also drew a place's size as content's odds say, steepened a place's bank past 176 m and blended level parts that overlap, which are all rules of DESIGN.md. 16.3 to 17.0 stand on a km² outside places, and no ground before a door lies more than 0.25 m off its floor.
- A list is 12 560 bytes, a lone building 12, the builder 52 912.
- The costliest square found takes 32 802 lands, and no row comes nearer its cap than places, 396 of 621. The 32 named squares are in the core's `costliest`.
- On the reference machine (rob1, 2026-12-24, release, other processes 0.0 % of the CPU; `step6-bench-1.txt` and `step6-pool.txt` in the share's `mork/map-squares/`): the first run of the bench, at c4bf426b, holds P = 2 with the slowest alone at 23.89 ms of 66.7 and none late, and every slower pace holds. The pool, 2849 squares of 68 contents, at 03de7256: the slowest takes 23.59 ms of CPU and the 32nd 20.14, and 18 of those 32 were not named. The bench over those 32, at 40972476 (`step6-bench-2.txt`, other processes 0.3 %): P = 2 holds, the slowest alone 24.12 ms and none late. `mise run deploy U-PZS647AMJC2QUWZG world --ignored --exact map_squares::bench` runs it again.
- Step 6 is reviewed (`step6-review.md` beside those files): the pace holds as a measured target, with no change to the code.
- A lone building's rule over a tunnel changes none of the 16 867.
- The nearest point says at most 0.08 voxels too far up to 127 voxels off, on 395 roads of maps and 798 made ones that a way may take (DESIGN.md, "Lone buildings").
- A difference of 17/256 from the sketch at a spot between nodes comes from the sketch cutting towards nought at negative coordinates where the generator rounds down, and the nodes agree.
- Step 3 is reviewed, its fixes checked, and closed.
- Tunnels: over 2014 links of seeds 5 to 7 and 11 088 nodes beside bores, way, heights, kind, bores and depth equal the sketch's with all rules but for four links. Two have a mouth where a town's reserve, 160 m at most, is nearer than the sketch's 192 m, one has a tunnel 4 m longer because the sketch tests whole voxels, and in one the sketch carries a tunnel one test farther, since its shorter try grows on after it is long enough. Of 576 main roads of seeds 101 to 118 the generator breaks 50 and the sketch without the new rules 53, none of them one the sketch keeps.
- Rules: with all of them 154 of 1536 main roads break, for 150 without, in the sketch. Both ends of every link agree on grids of equal lengths, in the generator's own selection.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a square's work is held by an octagon round each link, ties in an order that ends, and 500 m of tunnel a link, and why no shared store of roads
- [ ] decision: a tunnel's rock is asked for as a whole layer of cells, which is proven at the nodes, and not as a thickness
- [ ] learning: on a grid without an edge, breaking ties by plain numbers can leave places apart, since a chain of earlier links need not end
- [ ] learning: the count of the dearest kind of work does not rank runs by time; to find the slowest inputs, time all that a search kept
- [ ] backlog: for slice/faceted-ground: the ground is held to a building's floor at five points only, so whoever builds the foundation fills each column down to its own ground
